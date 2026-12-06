use super::{engine_worker, EngineRuntime};
use crate::{config::AppConfig, error::ApiError};
use actix_web::{get, post, web, HttpRequest, HttpResponse, Responder};
use blake2::{Blake2b512, Digest};
use quickbit_engine::Signal;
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
    status: String,
    payload: Value,
    created_at: chrono::DateTime<chrono::Utc>,
    processed_at: Option<chrono::DateTime<chrono::Utc>>,
    error: Option<String>,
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

#[post("/v1/projects")]
async fn create_project(
    request: HttpRequest,
    config: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    body: web::Json<ProjectCreate>,
) -> Result<HttpResponse, ApiError> {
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
    if body.allowed_origins.len() > 100
        || body.allowed_origins.iter().any(|origin| origin.len() > 512)
    {
        return Err(ApiError::Unprocessable(
            "allowed_origins contains an invalid value".to_owned(),
        ));
    }
    if !(1..=10_000).contains(&body.rate_limit_per_minute) {
        return Err(ApiError::Unprocessable(
            "rate_limit_per_minute must be between 1 and 10000".to_owned(),
        ));
    }

    let widget_key = new_key();
    let service_key = new_key();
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
    insert_key(
        &mut transaction,
        engine_project_id,
        &service_key,
        vec!["signals:read".to_owned(), "intelligence:read".to_owned()],
    )
    .await?;
    transaction.commit().await?;

    Ok(HttpResponse::Created().json(json!({
        "engine_project_id": engine_project_id,
        "name": name,
        "widget_key": widget_key,
        "service_key": service_key,
    })))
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
        "SELECT id, status, payload, created_at, processed_at, error \
         FROM engine_signals WHERE engine_project_id = $1 \
         ORDER BY created_at DESC LIMIT $2 OFFSET $3",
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
        "SELECT id, status, payload, created_at, processed_at, error \
         FROM engine_signals WHERE id = $1 AND engine_project_id = $2",
    )
    .bind(*signal_id)
    .bind(key.engine_project_id)
    .fetch_optional(pool.get_ref())
    .await?
    .ok_or_else(|| ApiError::NotFound("Signal not found".to_owned()))?;
    Ok(HttpResponse::Ok().json(signal_row_json(row)))
}

fn signal_row_json(row: SignalRow) -> Value {
    json!({
        "id": row.id,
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
        .service(create_signal)
        .service(verify_widget)
        .service(list_signals)
        .service(get_signal);
}

pub fn start_workers(pool: PgPool, runtime: web::Data<EngineRuntime>, concurrency: usize) {
    engine_worker::start(pool, runtime, concurrency.clamp(1, 32));
}
