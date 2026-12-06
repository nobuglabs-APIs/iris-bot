use super::{engine_worker, EngineRuntime};
use crate::{config::AppConfig, error::ApiError};
use actix_web::{delete, get, patch, post, web, HttpRequest, HttpResponse, Responder};
use blake2::{Blake2b512, Digest};
use quickbit_engine::{
    classify_case_layers, derive_decision_with_evidence, infer_root_cause, rank_decisions,
    CaseSummary, DecisionSummary, Signal,
};
use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{postgres::PgPool, FromRow};
use std::sync::LazyLock;
use uuid::Uuid;

static PII_PATTERNS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        ("email", r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}"),
        ("card", r"(?:\d{4}[ -]?){3}\d{4}|\b\d{13,19}\b"),
        (
            "phone",
            r"(?:\+?\d{1,3}[-.\s]?)?(?:\(\d{2,3}\)|\d{2,3})[-.\s]?\d{3,5}[-.\s]?\d{4}",
        ),
        ("ip", r"\b(?:\d{1,3}\.){3}\d{1,3}\b"),
    ]
    .into_iter()
    .map(|(kind, pattern)| {
        (
            kind,
            Regex::new(pattern).expect("static PII regex must compile"),
        )
    })
    .collect()
});

#[derive(Deserialize)]
struct ProjectCreate {
    name: String,
    #[serde(default)]
    external_reference: Option<String>,
    #[serde(default)]
    allowed_origins: Vec<String>,
    #[serde(default = "default_project_rate_limit")]
    rate_limit_per_minute: i32,
    #[serde(default = "default_create_service_key")]
    create_service_key: bool,
}

#[derive(Deserialize)]
struct ProjectUpdate {
    name: String,
    allowed_origins: Vec<String>,
    rate_limit_per_minute: Option<i32>,
}

#[derive(Deserialize)]
struct WidgetKeyReplace {
    widget_key: String,
}

#[derive(Deserialize)]
struct ServiceKeyReplace {
    service_key: String,
}

#[derive(Deserialize)]
struct ProjectDeleteBatch {
    engine_project_ids: Vec<Uuid>,
}

#[derive(Deserialize)]
struct SignalCreate {
    content: String,
    #[serde(default = "default_source")]
    source: String,
    #[serde(default = "empty_object")]
    metadata: Value,
}

#[derive(Deserialize)]
struct WidgetVerify {}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default = "default_limit")]
    limit: i64,
    #[serde(default)]
    offset: i64,
}

#[derive(FromRow)]
struct ProjectKey {
    engine_project_id: Uuid,
    permissions: Vec<String>,
    allowed_origins: Value,
}

#[derive(FromRow)]
struct SignalRow {
    id: Uuid,
    cluster_id: Option<Uuid>,
    status: String,
    payload: Value,
    created_at: chrono::DateTime<chrono::Utc>,
    processed_at: Option<chrono::DateTime<chrono::Utc>>,
    error: Option<String>,
}

#[derive(Clone, FromRow)]
struct CaseRow {
    id: Uuid,
    cluster_id: Uuid,
    summary: Value,
    semantic_score: f64,
    signal_ids: Vec<Uuid>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(FromRow)]
struct StoredCaseRow {
    id: Uuid,
    cluster_id: Uuid,
    summary: Value,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(FromRow)]
struct ClusterViewRow {
    id: Uuid,
    title: String,
    signal_count: i32,
    semantic_score: f64,
    created_at: chrono::DateTime<chrono::Utc>,
    last_seen: chrono::DateTime<chrono::Utc>,
}

fn default_source() -> String {
    "api".to_owned()
}

fn empty_object() -> Value {
    json!({})
}

fn default_limit() -> i64 {
    50
}

fn default_project_rate_limit() -> i32 {
    60
}

fn default_create_service_key() -> bool {
    true
}

#[post("/v1/projects")]
async fn create_project(
    request: HttpRequest,
    config: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    body: web::Json<ProjectCreate>,
) -> Result<HttpResponse, ApiError> {
    authorize_admin(&request, &config)?;

    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::Unprocessable(
            "name must contain between 1 and 120 characters".to_owned(),
        ));
    }
    let external_reference = body
        .external_reference
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if external_reference.is_some_and(|value| value.len() > 255) {
        return Err(ApiError::Unprocessable(
            "external_reference must not exceed 255 characters".to_owned(),
        ));
    }
    validate_project_settings(name, &body.allowed_origins, body.rate_limit_per_minute)?;

    let widget_key = new_key();
    let service_key = body.create_service_key.then(new_key);
    let mut transaction = pool.begin().await?;
    let engine_project_id = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO engine_projects (id, name, external_reference, allowed_origins, rate_limit_per_minute) \
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (external_reference) DO NOTHING RETURNING id",
    )
    .bind(Uuid::new_v4())
    .bind(name)
    .bind(external_reference)
    .bind(json!(body.allowed_origins))
    .bind(body.rate_limit_per_minute)
    .fetch_optional(&mut *transaction)
    .await?;

    let Some(engine_project_id) = engine_project_id else {
        let existing_id = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM engine_projects WHERE external_reference = $1",
        )
        .bind(external_reference)
        .fetch_one(&mut *transaction)
        .await?;
        transaction.commit().await?;
        return Ok(HttpResponse::Ok().json(json!({
            "engine_project_id": existing_id,
            "name": name,
            "widget_key": null,
            "service_key": null,
            "existing": true,
        })));
    };

    insert_key(
        &mut transaction,
        engine_project_id,
        &widget_key,
        vec!["signals:write".to_owned()],
    )
    .await?;
    if let Some(service_key) = service_key.as_deref() {
        insert_key(
            &mut transaction,
            engine_project_id,
            service_key,
            vec!["signals:read".to_owned(), "intelligence:read".to_owned()],
        )
        .await?;
    }
    transaction.commit().await?;

    Ok(HttpResponse::Created().json(json!({
        "engine_project_id": engine_project_id,
        "name": name,
        "widget_key": widget_key,
        "service_key": service_key,
    })))
}

#[patch("/v1/projects/{engine_project_id}")]
async fn update_project(
    request: HttpRequest,
    config: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    path: web::Path<Uuid>,
    body: web::Json<ProjectUpdate>,
) -> Result<HttpResponse, ApiError> {
    authorize_admin(&request, &config)?;
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::Unprocessable(
            "name must contain between 1 and 120 characters".to_owned(),
        ));
    }
    validate_origins(&body.allowed_origins)?;
    if body
        .rate_limit_per_minute
        .is_some_and(|limit| !(1..=10_000).contains(&limit))
    {
        return Err(ApiError::Unprocessable(
            "rate_limit_per_minute must be between 1 and 10000".to_owned(),
        ));
    }
    let updated = sqlx::query(
        "UPDATE engine_projects SET name = $2, allowed_origins = $3, rate_limit_per_minute = COALESCE($4, rate_limit_per_minute) WHERE id = $1",
    )
    .bind(path.into_inner())
    .bind(name)
    .bind(json!(body.allowed_origins))
    .bind(body.rate_limit_per_minute)
    .execute(pool.get_ref())
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(ApiError::NotFound("Engine project not found".to_owned()));
    }
    Ok(HttpResponse::Ok().json(json!({ "status": "updated" })))
}

#[post("/v1/projects/{project_id}/intelligence/refresh")]
async fn refresh_project_intelligence(
    request: HttpRequest,
    path: web::Path<Uuid>,
    pool: web::Data<PgPool>,
    config: web::Data<AppConfig>,
) -> Result<HttpResponse, ApiError> {
    authorize_admin(&request, &config)?;
    let engine_project_id = path.into_inner();
    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM engine_projects WHERE id = $1)",
    )
    .bind(engine_project_id)
    .fetch_one(pool.get_ref())
    .await?;
    if !exists {
        return Err(ApiError::NotFound("Engine project not found".to_owned()));
    }
    let job_id = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO engine_intelligence_refresh_jobs (id, engine_project_id, status) \
         VALUES ($1, $2, 'queued') \
         ON CONFLICT (engine_project_id) WHERE status IN ('queued', 'processing') \
         DO UPDATE SET updated_at = now() \
         RETURNING id",
    )
    .bind(Uuid::new_v4())
    .bind(engine_project_id)
    .fetch_one(pool.get_ref())
    .await?;
    Ok(HttpResponse::Accepted().json(json!({
        "status": "queued",
        "engine_project_id": engine_project_id,
        "job_id": job_id,
    })))
}

#[delete("/v1/projects/{engine_project_id}")]
async fn delete_project(
    request: HttpRequest,
    config: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    path: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    authorize_admin(&request, &config)?;
    sqlx::query("DELETE FROM engine_projects WHERE id = $1")
        .bind(path.into_inner())
        .execute(pool.get_ref())
        .await?;
    Ok(HttpResponse::Ok().json(json!({ "status": "deleted" })))
}

#[post("/v1/projects/batch")]
async fn delete_projects(
    request: HttpRequest,
    config: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    body: web::Json<ProjectDeleteBatch>,
) -> Result<HttpResponse, ApiError> {
    authorize_admin(&request, &config)?;
    if body.engine_project_ids.len() > 1000 {
        return Err(ApiError::Unprocessable(
            "at most 1000 engine_project_ids can be deleted at once".to_owned(),
        ));
    }
    let ids = body
        .engine_project_ids
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let mut transaction = pool.begin().await?;
    if !ids.is_empty() {
        sqlx::query("DELETE FROM engine_projects WHERE id = ANY($1)")
            .bind(&ids)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(HttpResponse::Ok().json(json!({ "status": "deleted", "count": ids.len() })))
}

#[post("/v1/projects/{engine_project_id}/widget-key")]
async fn replace_widget_key(
    request: HttpRequest,
    config: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    path: web::Path<Uuid>,
    body: web::Json<WidgetKeyReplace>,
) -> Result<HttpResponse, ApiError> {
    authorize_admin(&request, &config)?;
    if !valid_widget_key(&body.widget_key) {
        return Err(ApiError::Unprocessable(
            "widget_key must use the qbe_live_<32 hex>_<32 hex> format".to_owned(),
        ));
    }

    let engine_project_id = path.into_inner();
    let mut transaction = pool.begin().await?;
    let exists =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM engine_projects WHERE id = $1 FOR UPDATE")
            .bind(engine_project_id)
            .fetch_optional(&mut *transaction)
            .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound("Engine project not found".to_owned()));
    }

    sqlx::query(
        "UPDATE engine_api_keys SET revoked_at = now() WHERE engine_project_id = $1 AND revoked_at IS NULL AND permissions @> ARRAY['signals:write']::text[]",
    )
    .bind(engine_project_id)
    .execute(&mut *transaction)
    .await?;
    let inserted = sqlx::query(
        "INSERT INTO engine_api_keys (id, engine_project_id, key_hash, permissions) \
         VALUES ($1, $2, $3, ARRAY['signals:write']::text[]) \
         ON CONFLICT (key_hash) DO UPDATE SET revoked_at = NULL \
         WHERE engine_api_keys.engine_project_id = EXCLUDED.engine_project_id \
           AND engine_api_keys.permissions @> ARRAY['signals:write']::text[]",
    )
    .bind(Uuid::new_v4())
    .bind(engine_project_id)
    .bind(hash_key(&body.widget_key))
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(ApiError::Conflict(
            "widget_key conflicts with a non-widget Engine key".to_owned(),
        ));
    }
    transaction.commit().await?;
    Ok(HttpResponse::Ok().json(json!({
        "engine_project_id": engine_project_id,
        "status": "updated",
    })))
}

#[post("/v1/projects/{engine_project_id}/service-key")]
async fn replace_service_key(
    request: HttpRequest,
    config: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    path: web::Path<Uuid>,
    body: web::Json<ServiceKeyReplace>,
) -> Result<HttpResponse, ApiError> {
    authorize_admin(&request, &config)?;
    if !valid_widget_key(&body.service_key) {
        return Err(ApiError::Unprocessable(
            "service_key must use the qbe_live_<32 hex>_<32 hex> format".to_owned(),
        ));
    }

    let engine_project_id = path.into_inner();
    let mut transaction = pool.begin().await?;
    let exists =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM engine_projects WHERE id = $1 FOR UPDATE")
            .bind(engine_project_id)
            .fetch_optional(&mut *transaction)
            .await?;
    if exists.is_none() {
        return Err(ApiError::NotFound("Engine project not found".to_owned()));
    }

    sqlx::query(
        "UPDATE engine_api_keys SET revoked_at = now() WHERE engine_project_id = $1 AND revoked_at IS NULL AND permissions = ARRAY['signals:read','intelligence:read']::text[]",
    )
    .bind(engine_project_id)
    .execute(&mut *transaction)
    .await?;
    let inserted = sqlx::query(
        "INSERT INTO engine_api_keys (id, engine_project_id, key_hash, permissions) \
         VALUES ($1, $2, $3, ARRAY['signals:read','intelligence:read']::text[]) \
         ON CONFLICT (key_hash) DO UPDATE SET revoked_at = NULL \
         WHERE engine_api_keys.engine_project_id = EXCLUDED.engine_project_id \
           AND engine_api_keys.permissions = ARRAY['signals:read','intelligence:read']::text[]",
    )
    .bind(Uuid::new_v4())
    .bind(engine_project_id)
    .bind(hash_key(&body.service_key))
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Err(ApiError::Conflict(
            "service_key conflicts with a non-service Engine key".to_owned(),
        ));
    }
    transaction.commit().await?;
    Ok(HttpResponse::Ok().json(json!({
        "engine_project_id": engine_project_id,
        "status": "updated",
    })))
}

fn authorize_admin(request: &HttpRequest, config: &AppConfig) -> Result<(), ApiError> {
    let supplied = request
        .headers()
        .get("x-engine-admin-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !constant_time_eq(supplied.as_bytes(), config.engine_admin_token.as_bytes()) {
        return Err(ApiError::Unauthorized(
            "Invalid engine admin token".to_owned(),
        ));
    }
    Ok(())
}

fn validate_project_settings(
    name: &str,
    origins: &[String],
    rate_limit_per_minute: i32,
) -> Result<(), ApiError> {
    if name.is_empty() || name.chars().count() > 120 {
        return Err(ApiError::Unprocessable(
            "name must contain between 1 and 120 characters".to_owned(),
        ));
    }
    validate_origins(origins)?;
    if !(1..=10_000).contains(&rate_limit_per_minute) {
        return Err(ApiError::Unprocessable(
            "rate_limit_per_minute must be between 1 and 10000".to_owned(),
        ));
    }
    Ok(())
}

fn validate_origins(origins: &[String]) -> Result<(), ApiError> {
    if origins.len() > 100
        || origins
            .iter()
            .any(|origin| origin.len() > 512 || !is_valid_origin(origin))
    {
        return Err(ApiError::Unprocessable(
            "allowed_origins must contain valid HTTP(S) origins".to_owned(),
        ));
    }
    Ok(())
}

fn is_valid_origin(origin: &str) -> bool {
    let Ok(url) = url::Url::parse(origin) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && !origin.ends_with('/')
}

fn valid_widget_key(key: &str) -> bool {
    let Some(suffix) = key.strip_prefix("qbe_live_") else {
        return false;
    };
    let Some((first, second)) = suffix.split_once('_') else {
        return false;
    };
    first.len() == 32
        && second.len() == 32
        && first.bytes().all(|byte| byte.is_ascii_hexdigit())
        && second.bytes().all(|byte| byte.is_ascii_hexdigit())
}

async fn insert_key(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    engine_project_id: Uuid,
    key: &str,
    permissions: Vec<String>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO engine_api_keys (id, engine_project_id, key_hash, permissions) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(Uuid::new_v4())
    .bind(engine_project_id)
    .bind(hash_key(key))
    .bind(permissions)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

#[post("/v1/signals")]
async fn create_signal(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    body: web::Json<SignalCreate>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "signals:write").await?;
    verify_origin(&request, &key.allowed_origins)?;
    let content = body.content.trim();
    if content.is_empty() || content.chars().count() > 5_000 {
        return Err(ApiError::Unprocessable(
            "content must contain between 1 and 5000 characters".to_owned(),
        ));
    }
    let source = body.source.trim();
    if source.is_empty() || source.len() > 64 {
        return Err(ApiError::Unprocessable(
            "source must contain between 1 and 64 characters".to_owned(),
        ));
    }
    consume_signal_quota(pool.get_ref(), key.engine_project_id).await?;

    let (content, mut pii_flags) = mask_pii(content);
    let mut metadata = body.metadata.clone();
    pii_flags.extend(mask_metadata(&mut metadata));
    if !pii_flags.is_empty() {
        pii_flags.sort();
        pii_flags.dedup();
        metadata["pii_flags"] = json!(pii_flags);
    }

    let signal_id = Uuid::new_v4();
    let mut signal = Signal::new(content);
    signal.source = source.to_owned();
    signal.metadata = metadata;
    let payload = serde_json::to_value(&signal)
        .map_err(|_| ApiError::Unprocessable("invalid signal payload".to_owned()))?;
    sqlx::query(
        "INSERT INTO engine_signals (id, engine_project_id, source, status, payload) \
         VALUES ($1, $2, $3, 'queued', $4)",
    )
    .bind(signal_id)
    .bind(key.engine_project_id)
    .bind(source)
    .bind(payload)
    .execute(pool.get_ref())
    .await?;

    Ok(HttpResponse::Accepted().json(json!({
        "id": signal_id,
        "engine_project_id": key.engine_project_id,
        "status": "queued",
    })))
}

#[post("/v1/widget/verify")]
async fn verify_widget(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    _body: web::Json<WidgetVerify>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "signals:write").await?;
    verify_origin(&request, &key.allowed_origins)?;
    Ok(HttpResponse::Ok().json(json!({
        "valid": true,
        "engine_project_id": key.engine_project_id,
    })))
}

#[get("/v1/signals")]
async fn list_signals(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    query: web::Query<ListQuery>,
) -> Result<impl Responder, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "signals:read").await?;
    let limit = query.limit.clamp(1, 100);
    let offset = query.offset.max(0);
    let rows = sqlx::query_as::<_, SignalRow>(
        "SELECT s.id, mapping.cluster_id, s.status, s.payload, s.created_at, s.processed_at, s.error \
         FROM engine_signals s LEFT JOIN engine_signal_clusters mapping \
         ON mapping.signal_id = s.id AND mapping.engine_project_id = s.engine_project_id \
         WHERE s.engine_project_id = $1 ORDER BY s.created_at DESC LIMIT $2 OFFSET $3",
    )
    .bind(key.engine_project_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool.get_ref())
    .await?;
    Ok(web::Json(
        json!({ "data": rows.into_iter().map(signal_row_json).collect::<Vec<_>>() }),
    ))
}

#[get("/v1/signals/{signal_id}")]
async fn get_signal(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    signal_id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "signals:read").await?;
    let row = sqlx::query_as::<_, SignalRow>(
        "SELECT s.id, mapping.cluster_id, s.status, s.payload, s.created_at, s.processed_at, s.error \
         FROM engine_signals s LEFT JOIN engine_signal_clusters mapping \
         ON mapping.signal_id = s.id AND mapping.engine_project_id = s.engine_project_id \
         WHERE s.id = $1 AND s.engine_project_id = $2",
    )
    .bind(*signal_id)
    .bind(key.engine_project_id)
    .fetch_optional(pool.get_ref())
    .await?
    .ok_or_else(|| ApiError::NotFound("Signal not found".to_owned()))?;
    Ok(HttpResponse::Ok().json(signal_row_json(row)))
}

#[get("/v1/cases")]
async fn list_cases(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    query: web::Query<ListQuery>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "intelligence:read").await?;
    let limit = query.limit.clamp(1, 100);
    let offset = query.offset.max(0);
    let rows = sqlx::query_as::<_, StoredCaseRow>(
        "SELECT id, cluster_id, summary, created_at, updated_at FROM engine_cases \
         WHERE engine_project_id = $1 ORDER BY updated_at DESC, id LIMIT $2 OFFSET $3",
    )
    .bind(key.engine_project_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool.get_ref())
    .await?;
    Ok(HttpResponse::Ok().json(json!({
        "data": rows.into_iter().map(case_row_json).collect::<Vec<_>>()
    })))
}

#[get("/v1/cases/{case_id}")]
async fn get_case(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    case_id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "intelligence:read").await?;
    let row = sqlx::query_as::<_, StoredCaseRow>(
        "SELECT id, cluster_id, summary, created_at, updated_at FROM engine_cases \
         WHERE id = $1 AND engine_project_id = $2",
    )
    .bind(*case_id)
    .bind(key.engine_project_id)
    .fetch_optional(pool.get_ref())
    .await?
    .ok_or_else(|| ApiError::NotFound("Case not found".to_owned()))?;
    Ok(HttpResponse::Ok().json(case_row_json(row)))
}

#[get("/v1/insights")]
async fn list_insights(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    query: web::Query<ListQuery>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "intelligence:read").await?;
    let rows = list_case_rows(pool.get_ref(), key.engine_project_id, &query).await?;
    Ok(HttpResponse::Ok().json(json!({
        "data": rows.into_iter().map(insight_json).collect::<Vec<_>>()
    })))
}

#[get("/v1/recommendations")]
async fn list_recommendations(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    query: web::Query<ListQuery>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "intelligence:read").await?;
    let rows = list_case_rows(pool.get_ref(), key.engine_project_id, &query).await?;
    Ok(HttpResponse::Ok().json(json!({
        "data": rows.into_iter().map(recommendation_json).collect::<Vec<_>>()
    })))
}

#[get("/v1/decisions")]
async fn list_decisions(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    query: web::Query<ListQuery>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "intelligence:read").await?;
    let rows = sqlx::query_as::<_, CaseRow>(
        "SELECT ec.id, ec.cluster_id, ec.summary, COALESCE(c.semantic_score, 0) AS semantic_score, \
         ARRAY(SELECT isc.signal_id FROM engine_signal_clusters isc \
               WHERE isc.cluster_id = ec.cluster_id ORDER BY isc.created_at, isc.signal_id) AS signal_ids, \
         ec.created_at, ec.updated_at FROM engine_cases ec \
         LEFT JOIN engine_clusters c ON c.id = ec.cluster_id \
         WHERE ec.engine_project_id = $1 ORDER BY ec.updated_at DESC, ec.id",
    )
    .bind(key.engine_project_id)
    .fetch_all(pool.get_ref())
    .await?;

    let mut decisions = Vec::<DecisionSummary>::with_capacity(rows.len());
    let mut cases_by_id = std::collections::HashMap::with_capacity(rows.len());
    for row in rows {
        let mut summary = serde_json::from_value::<CaseSummary>(row.summary.clone())
            .map_err(|error| ApiError::Internal(sqlx::Error::Decode(Box::new(error))))?;
        summary.id = row.id.to_string();
        summary.evidence_strength = evidence_strength(&row);
        let insight = insight_json(row.clone());
        let confidence = insight
            .get("confidence")
            .and_then(Value::as_f64)
            .unwrap_or_default();
        let decision = derive_decision_with_evidence(&summary, confidence, evidence_strength(&row));
        cases_by_id.insert(decision.id.clone(), row);
        decisions.push(decision);
    }

    let limit = usize::try_from(query.limit.clamp(1, 100)).unwrap_or(100);
    let offset = usize::try_from(query.offset.max(0)).unwrap_or(usize::MAX);
    let decisions = rank_decisions(decisions)
        .into_iter()
        .skip(offset)
        .take(limit)
        .filter_map(|decision| {
            let row = cases_by_id.get(&decision.id)?;
            Some(json!({
                "id": decision.id,
                "rank": decision.rank,
                "score": decision.score,
                "priority": decision.priority,
                "confidence": decision.confidence,
                "version": decision.version,
                "reason": decision.reason,
                "root_cause": decision.root_cause,
                "narrative": Value::Null,
                "rationale": Value::Null,
                "recommendation": recommendation_json(row.clone()),
                "created_at": row.created_at,
            }))
        })
        .collect::<Vec<_>>();
    Ok(HttpResponse::Ok().json(json!({ "data": decisions })))
}

async fn list_case_rows(
    pool: &PgPool,
    engine_project_id: Uuid,
    query: &ListQuery,
) -> Result<Vec<CaseRow>, ApiError> {
    let limit = query.limit.clamp(1, 100);
    let offset = query.offset.max(0);
    Ok(sqlx::query_as::<_, CaseRow>(
        "SELECT ec.id, ec.cluster_id, ec.summary, COALESCE(c.semantic_score, 0) AS semantic_score, \
         ARRAY(SELECT isc.signal_id FROM engine_signal_clusters isc \
               WHERE isc.cluster_id = ec.cluster_id ORDER BY isc.created_at, isc.signal_id) AS signal_ids, \
         ec.created_at, ec.updated_at FROM engine_cases ec \
         LEFT JOIN engine_clusters c ON c.id = ec.cluster_id \
         WHERE ec.engine_project_id = $1 ORDER BY ec.updated_at DESC, ec.id LIMIT $2 OFFSET $3",
    )
    .bind(engine_project_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?)
}

fn insight_json(row: CaseRow) -> Value {
    let total = summary_count(&row.summary, "total_signals");
    let severity = summary_number(&row.summary, "severity_score").clamp(0.0, 1.0);
    let evidence = evidence_strength(&row);
    let impact = summary_number(&row.summary, "impact_score").clamp(0.0, 1.0);
    let recurrence = summary_number(&row.summary, "recurrence_score").clamp(0.0, 1.0);
    let trend_score = summary_number(&row.summary, "trend_score").clamp(0.0, 1.0);
    // The persisted centroid similarity is the deterministic semantic proxy;
    // it does not claim parity with the legacy embedding model score.
    let confidence = round2(
        (row.semantic_score.clamp(0.0, 1.0) * 0.25
            + impact * 0.15
            + severity * 0.15
            + recurrence * 0.15
            + trend_score * 0.15
            + evidence * 0.15)
            .clamp(0.0, 1.0),
    );
    let category = summary_text(&row.summary, "category").unwrap_or("product");
    let intent = summary_text(&row.summary, "intent").unwrap_or("issues");
    let who = if total == 1 { "user" } else { "users" };
    let mut description = format!(
        "{total} {who} reported {category} related {intent}. Severity {:.0}%; impact {:.0}%.",
        severity * 100.0,
        impact * 100.0,
    );
    let (layers, multi_layer, _) = case_classification(&row.summary);
    let layers = layers.into_iter().map(Value::String).collect::<Vec<_>>();
    let failure_modes = row
        .summary
        .get("failure_modes")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    if multi_layer {
        let layer_names = layers
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" and ");
        description.push_str(&format!(
            " Failures span the {layer_names} layers ({failure_modes})."
        ));
    }
    if let Some(correlation) = row.summary.get("correlation") {
        if let Some(strength) = correlation.get("strength").and_then(Value::as_f64) {
            let method = correlation
                .get("method")
                .and_then(Value::as_str)
                .unwrap_or("co-occurrence");
            description.push_str(&format!(
                " Correlation strength {:.0}% ({method}).",
                strength * 100.0
            ));
        }
    }
    let trend = if trend_score >= 0.30 {
        "rising"
    } else {
        "stable"
    };

    json!({
        "id": row.id,
        "title": summary_text(&row.summary, "title").unwrap_or("Product issue"),
        "description": description,
        "narrative": Value::Null,
        "confidence": confidence,
        "trend": trend,
        "urgency": insight_urgency(confidence),
        "score": Value::Null,
        "layers": layers,
        "multi_layer": multi_layer,
        "failure_modes": row.summary.get("failure_modes").cloned().unwrap_or_else(|| json!([])),
        "correlation": row.summary.get("correlation").cloned().unwrap_or(Value::Null),
        "agreements": row.summary.get("agreements").cloned().unwrap_or(Value::Null),
        "relationships": row.summary.get("relationships").cloned().unwrap_or_else(|| json!([])),
        "hypotheses": row.summary.get("hypotheses").cloned().unwrap_or_else(|| json!([])),
    })
}

fn recommendation_json(row: CaseRow) -> Value {
    let severity = summary_number(&row.summary, "severity_score").clamp(0.0, 1.0);
    let impact = summary_number(&row.summary, "impact_score").clamp(0.0, 1.0);
    let title = summary_text(&row.summary, "title").unwrap_or("Product issue");
    let insight = insight_json(row.clone());
    let confidence = insight
        .get("confidence")
        .and_then(Value::as_f64)
        .unwrap_or_default();
    let expected_impact = round2((impact * 0.6 + severity * 0.4).min(1.0));
    let intent = summary_text(&row.summary, "intent").unwrap_or_default();
    let effort = match intent {
        "feature_request" | "request" => 0.8,
        "bug" => 0.4,
        _ => 0.5,
    };
    let category = summary_text(&row.summary, "category").unwrap_or("product");
    let base_reason = insight
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (layers, multi_layer, _) = case_classification(&row.summary);
    let (action, reason) = if multi_layer {
        let layers = if layers.is_empty() {
            "multiple layers".to_owned()
        } else {
            layers.join(" and ")
        };
        let failure_modes = row
            .summary
            .get("failure_modes")
            .and_then(Value::as_array)
            .map(|modes| {
                modes
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        (
            format!("Investigate {category} flow across {layers}"),
            format!(
                "{base_reason} Frontend and backend failures co-occur in the {category} workflow ({failure_modes}); investigate them together before treating them as isolated defects."
            ),
        )
    } else {
        let action_prefix = match intent {
            "bug" => "Fix",
            "performance" => "Optimize",
            "feature_request" | "request" => "Evaluate feature",
            "praise" => "Promote",
            _ => "Investigate",
        };
        let reason = match (
            infer_root_cause(summary_text(&row.summary, "category"), Some(intent)),
            intent,
        ) {
            (Some(root_cause), "bug" | "performance") => {
                format!("{base_reason} Most supported explanation: {root_cause}")
            }
            _ => base_reason.to_owned(),
        };
        (format!("{action_prefix} {category}"), reason)
    };
    let prediction = prediction_json(&row);
    let evidence = evidence_json(&row);
    json!({
        "id": row.id,
        "title": title,
        "priority": insight.get("urgency").and_then(Value::as_str).unwrap_or("low"),
        "action": action,
        "reason": reason,
        "confidence": confidence,
        "expected_impact": expected_impact,
        "effort": effort,
        "risk": round2(1.0 - confidence),
        "prediction": prediction,
        "evidence": evidence,
        "layers": row.summary.get("layers").cloned().unwrap_or_else(|| json!(case_classification(&row.summary).0)),
        "multi_layer": case_classification(&row.summary).1,
        "failure_modes": row.summary.get("failure_modes").cloned().unwrap_or_else(|| json!([])),
        "correlation": row.summary.get("correlation").cloned().unwrap_or(Value::Null),
        "agreements": row.summary.get("agreements").cloned().unwrap_or(Value::Null),
        "relationships": row.summary.get("relationships").cloned().unwrap_or_else(|| json!([])),
        "hypotheses": row.summary.get("hypotheses").cloned().unwrap_or_else(|| json!([])),
    })
}

fn evidence_strength(row: &CaseRow) -> f64 {
    let scores = evidence_scores(row);
    scores.iter().sum::<f64>() / scores.len() as f64
}

fn evidence_scores(row: &CaseRow) -> Vec<f64> {
    let total = summary_count(&row.summary, "total_signals");
    let mut scores = vec![
        (total as f64 / 5.0).min(1.0),
        summary_number(&row.summary, "quality_score").clamp(0.0, 1.0),
        summary_number(&row.summary, "severity_score").clamp(0.0, 1.0),
        row.semantic_score.clamp(0.0, 1.0),
        summary_number(&row.summary, "recurrence_score").clamp(0.0, 1.0),
        summary_number(&row.summary, "trend_score").clamp(0.0, 1.0),
    ];
    if let Some(correlation) = row
        .summary
        .get("correlation")
        .and_then(Value::as_object)
        .filter(|correlation| !correlation.is_empty())
    {
        scores.push(
            correlation
                .get("confidence")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
        );
    }
    if let Some(agreements) = row
        .summary
        .get("agreements")
        .filter(|agreements| agreements.get("informative").and_then(Value::as_bool) == Some(true))
    {
        scores.push(
            agreements
                .get("agreement_score")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .clamp(0.0, 1.0),
        );
    }
    scores
}

fn evidence_json(row: &CaseRow) -> Value {
    let total = summary_count(&row.summary, "total_signals");
    let negative = summary_count(&row.summary, "negative_signals");
    let quality = summary_number(&row.summary, "quality_score").clamp(0.0, 1.0);
    let severity = summary_number(&row.summary, "severity_score").clamp(0.0, 1.0);
    let recurrence = summary_number(&row.summary, "recurrence_score").clamp(0.0, 1.0);
    let trend = summary_number(&row.summary, "trend_score").clamp(0.0, 1.0);
    let semantic = row.semantic_score.clamp(0.0, 1.0);
    let signal_ids = json!(&row.signal_ids);
    let mut items = vec![
        json!({
            "kind": "frequency",
            "title": "Signal frequency",
            "description": format!("{total} signals belong to this problem."),
            "score": (total as f64 / 5.0).min(1.0),
            "signal_ids": signal_ids.clone(),
        }),
        json!({
            "kind": "quality",
            "title": "Signal quality",
            "description": format!("Mean signal quality is {quality:.2}."),
            "score": quality,
            "signal_ids": signal_ids.clone(),
        }),
        json!({
            "kind": "severity",
            "title": "Negative impact",
            "description": format!("{negative} signals are negative."),
            "score": severity,
            "signal_ids": signal_ids.clone(),
        }),
        json!({
            "kind": "semantic",
            "title": "Semantic coherence",
            "description": format!("Signals in the cluster have semantic coherence of {semantic:.2}."),
            "score": semantic,
            "signal_ids": signal_ids.clone(),
        }),
        json!({
            "kind": "recurrence",
            "title": "Recurrence",
            "description": format!("Recurrence score is {recurrence:.2}."),
            "score": recurrence,
            "signal_ids": signal_ids.clone(),
        }),
        json!({
            "kind": "trend",
            "title": "Trend",
            "description": format!("Trend score is {trend:.2}."),
            "score": trend,
            "signal_ids": signal_ids,
        }),
    ];
    if let Some(correlation) = row
        .summary
        .get("correlation")
        .and_then(Value::as_object)
        .filter(|correlation| !correlation.is_empty())
    {
        let basis = correlation
            .get("basis")
            .and_then(Value::as_array)
            .map(|basis| {
                basis
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .filter(|basis| !basis.is_empty())
            .unwrap_or_else(|| {
                format!(
                    "Correlation strength {:.2}.",
                    correlation
                        .get("strength")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)
                )
            });
        items.push(json!({
            "kind": "correlation",
            "title": "Signal correlation",
            "description": basis,
            "score": correlation.get("confidence").and_then(Value::as_f64).unwrap_or(0.0),
            "signal_ids": signal_ids.clone(),
        }));
    }
    if let Some(agreements) = row
        .summary
        .get("agreements")
        .filter(|agreements| agreements.get("informative").and_then(Value::as_bool) == Some(true))
    {
        let basis = agreements
            .get("basis")
            .and_then(Value::as_array)
            .map(|basis| {
                basis
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .filter(|basis| !basis.is_empty())
            .unwrap_or_else(|| {
                format!(
                    "Agreement {:.2}.",
                    agreements
                        .get("agreement_score")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0)
                )
            });
        items.push(json!({
            "kind": "coherence",
            "title": "Evidence agreement",
            "description": basis,
            "score": agreements.get("agreement_score").and_then(Value::as_f64).unwrap_or(0.0),
            "signal_ids": signal_ids,
        }));
    }
    Value::Array(items)
}

fn prediction_json(row: &CaseRow) -> Value {
    let severity = summary_number(&row.summary, "severity_score").clamp(0.0, 1.0);
    let trend = summary_number(&row.summary, "trend_score").clamp(0.0, 1.0);
    let recurrence = summary_number(&row.summary, "recurrence_score").clamp(0.0, 1.0);
    let probability = round2((0.35 + severity * 0.25 + trend * 0.25 + recurrence * 0.15).min(0.99));
    let risk = if probability >= 0.80 {
        "high"
    } else if probability >= 0.60 {
        "medium"
    } else {
        "low"
    };
    let statement = if trend >= 0.60 {
        "the issue is likely to continue growing"
    } else {
        "the issue is likely to persist if not addressed"
    };
    json!({
        "statement": statement,
        "risk": risk,
        "probability": probability,
        "horizon_hours": 24,
        "drivers": [
            format!("severity={severity:.2}"),
            format!("trend={trend:.2}"),
            format!("recurrence={recurrence:.2}"),
        ],
    })
}

fn insight_urgency(confidence: f64) -> &'static str {
    if confidence >= 0.85 {
        "critical"
    } else if confidence >= 0.70 {
        "high"
    } else if confidence >= 0.50 {
        "medium"
    } else {
        "low"
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn summary_count(summary: &Value, key: &str) -> usize {
    summary
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or_default()
}

fn summary_number(summary: &Value, key: &str) -> f64 {
    summary.get(key).and_then(Value::as_f64).unwrap_or_default()
}

fn summary_text<'a>(summary: &'a Value, key: &str) -> Option<&'a str> {
    summary
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

#[get("/v1/clusters")]
async fn list_clusters(
    request: HttpRequest,
    pool: web::Data<PgPool>,
    query: web::Query<ListQuery>,
) -> Result<HttpResponse, ApiError> {
    let key = authenticate(&request, pool.get_ref(), "intelligence:read").await?;
    let limit = query.limit.clamp(1, 100);
    let offset = query.offset.max(0);
    let rows = sqlx::query_as::<_, ClusterViewRow>(
        "SELECT id, title, signal_count, semantic_score, created_at, last_seen \
         FROM engine_clusters WHERE engine_project_id = $1 \
         ORDER BY last_seen DESC, id LIMIT $2 OFFSET $3",
    )
    .bind(key.engine_project_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool.get_ref())
    .await?;
    Ok(HttpResponse::Ok().json(json!({
        "data": rows.into_iter().map(|row| json!({
            "id": row.id,
            "title": row.title,
            "signal_count": row.signal_count,
            "semantic_score": row.semantic_score,
            "created_at": row.created_at,
            "last_seen": row.last_seen,
        })).collect::<Vec<_>>()
    })))
}

fn case_row_json(row: StoredCaseRow) -> Value {
    let (layers, multi_layer, pattern) = case_classification(&row.summary);
    let mut summary = row.summary.as_object().cloned().unwrap_or_default();
    summary.insert("layers".to_owned(), json!(layers));
    summary.insert("multi_layer".to_owned(), json!(multi_layer));
    summary.insert("pattern".to_owned(), json!(pattern));
    json!({
        "id": row.id,
        "cluster_id": row.cluster_id,
        "case": summary,
        "created_at": row.created_at,
        "updated_at": row.updated_at,
    })
}

fn case_classification(summary: &Value) -> (Vec<String>, bool, &'static str) {
    let failure_modes = summary
        .get("failure_modes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let signal_types = summary
        .get("signal_types")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    classify_case_layers(&failure_modes, &signal_types)
}

fn signal_row_json(row: SignalRow) -> Value {
    json!({
        "id": row.id,
        "cluster_id": row.cluster_id,
        "status": row.status,
        "signal": row.payload,
        "created_at": row.created_at,
        "processed_at": row.processed_at,
        "error": row.error,
    })
}

async fn authenticate(
    request: &HttpRequest,
    pool: &PgPool,
    required_permission: &str,
) -> Result<ProjectKey, ApiError> {
    let token = request
        .headers()
        .get("x-engine-key")
        .and_then(|value| value.to_str().ok())
        .or_else(|| {
            request
                .headers()
                .get("Authorization")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.strip_prefix("Bearer "))
        })
        .unwrap_or_default();
    if token.is_empty() {
        return Err(ApiError::Unauthorized("Missing engine key".to_owned()));
    }

    let key = sqlx::query_as::<_, ProjectKey>(
        "SELECT k.engine_project_id, k.permissions, p.allowed_origins \
         FROM engine_api_keys k JOIN engine_projects p ON p.id = k.engine_project_id \
         WHERE k.key_hash = $1 AND k.revoked_at IS NULL",
    )
    .bind(hash_key(token))
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ApiError::Unauthorized("Invalid engine key".to_owned()))?;
    if !key
        .permissions
        .iter()
        .any(|permission| permission == required_permission)
    {
        return Err(ApiError::Forbidden(
            "Engine key lacks permission".to_owned(),
        ));
    }
    Ok(key)
}

async fn consume_signal_quota(pool: &PgPool, engine_project_id: Uuid) -> Result<(), ApiError> {
    let accepted = sqlx::query_scalar::<_, Uuid>(
        "UPDATE engine_projects SET \
         rate_window_count = CASE WHEN rate_window_started_at <= now() - interval '1 minute' THEN 1 ELSE rate_window_count + 1 END, \
         rate_window_started_at = CASE WHEN rate_window_started_at <= now() - interval '1 minute' THEN now() ELSE rate_window_started_at END \
         WHERE id = $1 AND (rate_window_started_at <= now() - interval '1 minute' OR rate_window_count < rate_limit_per_minute) \
         RETURNING id",
    )
    .bind(engine_project_id)
    .fetch_optional(pool)
    .await?;
    if accepted.is_none() {
        return Err(ApiError::TooManyRequests(
            "Engine project signal rate limit exceeded".to_owned(),
        ));
    }
    Ok(())
}

fn verify_origin(request: &HttpRequest, allowed: &Value) -> Result<(), ApiError> {
    let Some(origin) = request
        .headers()
        .get("Origin")
        .and_then(|value| value.to_str().ok())
    else {
        return Ok(());
    };
    let Some(origins) = allowed.as_array() else {
        return Ok(());
    };
    if origins
        .iter()
        .any(|allowed| allowed.as_str() == Some(origin))
    {
        return Ok(());
    }
    Err(ApiError::Forbidden(
        "Origin is not allowed for this engine project".to_owned(),
    ))
}

fn new_key() -> String {
    format!(
        "qbe_live_{}_{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}

fn hash_key(key: &str) -> Vec<u8> {
    Blake2b512::digest(key.as_bytes()).to_vec()
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut difference = left.len() ^ right.len();
    for index in 0..left.len().max(right.len()) {
        difference |= usize::from(*left.get(index).unwrap_or(&0) ^ *right.get(index).unwrap_or(&0));
    }
    difference == 0
}

fn mask_pii(input: &str) -> (String, Vec<String>) {
    let mut output = input.to_owned();
    let mut flags = Vec::new();
    for (kind, pattern) in PII_PATTERNS.iter() {
        if pattern.is_match(&output) {
            output = pattern
                .replace_all(&output, format!("[{}]", kind.to_uppercase()))
                .into_owned();
            flags.push((*kind).to_owned());
        }
    }
    (output, flags)
}

fn mask_metadata(metadata: &mut Value) -> Vec<String> {
    const MASKED_KEYS: &[&str] = &[
        "message", "content", "stack", "feature", "action", "outcome", "error",
    ];
    let mut flags = Vec::new();
    let Some(object) = metadata.as_object_mut() else {
        *metadata = json!({});
        return flags;
    };
    for key in ["message", "content", "error"] {
        if let Some(value) = object
            .get_mut(key)
            .and_then(|value| value.as_str())
            .map(str::to_owned)
        {
            let (masked, found) = mask_pii(&value);
            object.insert(key.to_owned(), Value::String(masked));
            flags.extend(found);
        }
    }
    if let Some(events) = object.get_mut("event_data").and_then(Value::as_object_mut) {
        for key in MASKED_KEYS {
            if let Some(value) = events
                .get_mut(*key)
                .and_then(|value| value.as_str())
                .map(str::to_owned)
            {
                let (masked, found) = mask_pii(&value);
                events.insert((*key).to_owned(), Value::String(masked));
                flags.extend(found);
            }
        }
    }
    flags
}

pub fn configure(config: &mut web::ServiceConfig) {
    config
        .service(create_project)
        .service(refresh_project_intelligence)
        .service(update_project)
        .service(delete_projects)
        .service(delete_project)
        .service(replace_widget_key)
        .service(replace_service_key)
        .service(create_signal)
        .service(verify_widget)
        .service(list_signals)
        .service(get_signal)
        .service(list_cases)
        .service(get_case)
        .service(list_clusters)
        .service(list_insights)
        .service(list_recommendations)
        .service(list_decisions);
}

pub fn start_workers(pool: PgPool, runtime: web::Data<EngineRuntime>, concurrency: usize) {
    engine_worker::start(pool, runtime, concurrency.clamp(1, 32));
}
