use crate::{
    config::Config as AppConfig,
    models::{
        default_base_url, normalize_provider, ChatRequest, ConfigUpdate, ProviderRow, TestRequest,
    },
    plans::{self, PlanRow, PlanUpdate, ProjectPlanRow, ProjectPlanUpdate, QuotaError},
    providers,
};
use actix_web::{web, HttpRequest, HttpResponse, ResponseError};
use iris_bot_internal::{constant_time_eq, decrypt_secret, encrypt_secret, verify_turn};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::{fmt, time::Instant};
use uuid::Uuid;

const PLAN_COLUMNS: &str = "id, label, daily_token_limit, monthly_token_limit, \
     requests_per_minute, max_tokens_per_request, allowed_models, prompt_micros_per_1k, \
     completion_micros_per_1k, enabled";

#[derive(Debug)]
pub enum ApiError {
    Unauthorized(String),
    Forbidden(String),
    BadRequest(String),
    Conflict(String),
    NotFound(String),
    Provider(String),
    Quota(String),
    Internal(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized(message)
            | Self::Forbidden(message)
            | Self::BadRequest(message)
            | Self::Conflict(message)
            | Self::NotFound(message)
            | Self::Provider(message)
            | Self::Quota(message)
            | Self::Internal(message) => formatter.write_str(message),
        }
    }
}

impl ResponseError for ApiError {
    fn status_code(&self) -> actix_web::http::StatusCode {
        use actix_web::http::StatusCode;
        match self {
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Provider(_) => StatusCode::BAD_GATEWAY,
            Self::Quota(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn error_response(&self) -> HttpResponse {
        let code = match self {
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::BadRequest(_) => "invalid_request",
            Self::Conflict(_) => "conflict",
            Self::NotFound(_) => "not_found",
            Self::Provider(_) => "provider_error",
            Self::Quota(_) => "quota_exceeded",
            Self::Internal(_) => "internal_error",
        };
        let message = match self {
            Self::Internal(_) => "Internal error".to_owned(),
            Self::Provider(_) => self.to_string(),
            other => other.to_string(),
        };
        HttpResponse::build(self.status_code()).json(json!({
            "error": { "code": code, "message": message }
        }))
    }
}

pub fn configure(config: &mut web::ServiceConfig) {
    config
        .service(health)
        .service(live)
        .service(put_config)
        .service(get_config)
        .service(test_config)
        .service(get_usage)
        .service(list_plans)
        .service(get_plan)
        .service(put_plan)
        .service(get_project_plan)
        .service(put_project_plan)
        .service(delete_project_plan)
        .service(chat_completions);
}

#[actix_web::get("/health")]
async fn health() -> HttpResponse {
    HttpResponse::Ok().json(json!({"status": "ok", "service": "iris-bot-llm-gateway"}))
}

#[actix_web::get("/health/live")]
async fn live() -> HttpResponse {
    HttpResponse::Ok().json(json!({"status": "ok"}))
}

#[actix_web::put("/v1/admin/config")]
async fn put_config(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    body: web::Json<ConfigUpdate>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let provider = normalize_provider(&body.provider).map_err(ApiError::BadRequest)?;
    let model = body.model.trim();
    if model.is_empty() || model.chars().count() > 200 {
        return Err(ApiError::BadRequest(
            "model must contain between 1 and 200 characters".to_owned(),
        ));
    }
    let temperature = body.temperature.unwrap_or(0.4);
    if !(0.0..=2.0).contains(&temperature) {
        return Err(ApiError::BadRequest(
            "temperature must be between 0 and 2".to_owned(),
        ));
    }
    let max_tokens = body.max_tokens.unwrap_or(800);
    if !(1..=8192).contains(&max_tokens) {
        return Err(ApiError::BadRequest(
            "max_tokens must be between 1 and 8192".to_owned(),
        ));
    }

    let existing = sqlx::query_as::<_, ProviderRow>(
        "SELECT project_id, provider, base_url, model, api_key_enc, temperature, max_tokens \
         FROM llm_provider_configs WHERE project_id = $1",
    )
    .bind(body.project_id)
    .fetch_optional(pool.get_ref())
    .await
    .map_err(|error| internal(error, "load provider config"))?;
    let provider_changed = existing
        .as_ref()
        .is_some_and(|row| row.provider != provider);

    let base_url = if provider == "mock" {
        String::new()
    } else {
        match body
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(value) => crate::config::validate_base_url(value).map_err(ApiError::BadRequest)?,
            None if provider_changed => default_base_url(&provider).to_owned(),
            None => existing
                .as_ref()
                .map(|row| row.base_url.clone())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| default_base_url(&provider).to_owned()),
        }
    };
    if provider != "mock" && base_url.is_empty() {
        return Err(ApiError::BadRequest(
            "base_url is required for this provider".to_owned(),
        ));
    }

    let api_key_enc = if provider == "mock" {
        None
    } else {
        match body.api_key.as_deref() {
            Some("") => None,
            Some(key) => Some(
                encrypt_secret(&app.encryption_key, key.trim())
                    .map_err(|error| ApiError::Internal(error.to_string()))?,
            ),
            None if provider_changed => None,
            None => existing.and_then(|row| row.api_key_enc),
        }
    };

    sqlx::query(
        "INSERT INTO llm_provider_configs \
         (project_id, provider, base_url, model, api_key_enc, temperature, max_tokens) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (project_id) DO UPDATE SET \
           provider = EXCLUDED.provider, base_url = EXCLUDED.base_url, model = EXCLUDED.model, \
           api_key_enc = EXCLUDED.api_key_enc, temperature = EXCLUDED.temperature, \
           max_tokens = EXCLUDED.max_tokens, updated_at = now()",
    )
    .bind(body.project_id)
    .bind(&provider)
    .bind(&base_url)
    .bind(model)
    .bind(&api_key_enc)
    .bind(temperature)
    .bind(max_tokens)
    .execute(pool.get_ref())
    .await
    .map_err(|error| internal(error, "store provider config"))?;

    let row = load_provider(pool.get_ref(), body.project_id).await?;
    Ok(HttpResponse::Ok().json(row.view()))
}

#[actix_web::get("/v1/admin/config/{project_id}")]
async fn get_config(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    project_id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let row = load_provider(pool.get_ref(), *project_id).await?;
    Ok(HttpResponse::Ok().json(row.view()))
}

#[actix_web::post("/v1/admin/config/{project_id}/test")]
async fn test_config(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    project_id: web::Path<Uuid>,
    body: web::Json<TestRequest>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let row = load_provider(pool.get_ref(), *project_id).await?;
    let key = provider_key(&app, &row)?;
    let messages = json!([{
        "role": "user",
        "content": body.message.as_deref().unwrap_or("Reply with the single word OK.")
    }]);
    let client = reqwest::Client::new();
    let response = providers::complete(
        &client,
        &row,
        key,
        &messages,
        &json!([]),
        None,
        Some(64),
        app.request_timeout_seconds,
    )
    .await
    .map_err(|error| {
        tracing::warn!(error = %error, "provider test failed");
        ApiError::Provider(error.client_message())
    })?;
    let reply = response
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Ok(HttpResponse::Ok().json(json!({
        "ok": true,
        "provider": row.provider,
        "model": row.model,
        "reply": reply,
    })))
}

#[actix_web::get("/v1/admin/usage/{project_id}")]
async fn get_usage(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    project_id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let project_id = *project_id;
    let today_tokens = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(total_tokens), 0)::bigint FROM llm_usage \
         WHERE project_id = $1 AND status = 'ok' AND created_at >= date_trunc('day', now())",
    )
    .bind(project_id)
    .fetch_one(pool.get_ref())
    .await
    .map_err(|error| internal(error, "load today's usage"))?;
    let total_tokens = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(SUM(total_tokens), 0)::bigint FROM llm_usage \
         WHERE project_id = $1 AND status = 'ok'",
    )
    .bind(project_id)
    .fetch_one(pool.get_ref())
    .await
    .map_err(|error| internal(error, "load total usage"))?;
    let requests = sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM llm_usage WHERE project_id = $1 AND status = 'ok'",
    )
    .bind(project_id)
    .fetch_one(pool.get_ref())
    .await
    .map_err(|error| internal(error, "count requests"))?;
    let daily = sqlx::query_as::<_, (String, i64)>(
        "SELECT to_char(date_trunc('day', created_at), 'YYYY-MM-DD') AS day, \
         COALESCE(SUM(total_tokens), 0)::bigint AS tokens FROM llm_usage \
         WHERE project_id = $1 AND status = 'ok' AND created_at >= now() - interval '14 days' \
         GROUP BY 1 ORDER BY 1",
    )
    .bind(project_id)
    .fetch_all(pool.get_ref())
    .await
    .map_err(|error| internal(error, "load daily usage"))?;
    let summary = usage_summary(pool.get_ref(), project_id).await?;
    let assignment = load_assignment(pool.get_ref(), project_id).await?;
    let plan = assignment
        .as_ref()
        .map(|(assignment, plan)| {
            json!({
                "plan_id": plan.id,
                "label": plan.label,
                "managed": assignment.managed,
                "model_override": assignment.model_override,
                "entitlements": entitlements(plan, &summary),
            })
        })
        .unwrap_or(Value::Null);

    Ok(HttpResponse::Ok().json(json!({
        "project_id": project_id,
        "today_tokens": today_tokens,
        "month_tokens": summary.get("month_tokens").cloned().unwrap_or(json!(0)),
        "total_tokens": total_tokens,
        "requests": requests,
        "cost_micros": summary.get("cost_micros").cloned().unwrap_or(json!(0)),
        "daily_limit": app.daily_token_limit,
        "plan": plan,
        "daily": daily.into_iter().map(|(day, tokens)| json!({"day": day, "tokens": tokens})).collect::<Vec<_>>(),
    })))
}

// ── Managed plans ───────────────────────────────────────────────────────────

#[actix_web::get("/v1/admin/plans")]
async fn list_plans(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let rows = sqlx::query_as::<_, PlanRow>(&format!(
        "SELECT {PLAN_COLUMNS} FROM llm_plans ORDER BY daily_token_limit, id"
    ))
    .fetch_all(pool.get_ref())
    .await
    .map_err(|error| internal(error, "list plans"))?;
    Ok(HttpResponse::Ok().json(json!({
        "data": rows.iter().map(PlanRow::view).collect::<Vec<_>>(),
        "managed_provider_configured": app.managed_provider.is_some(),
    })))
}

#[actix_web::get("/v1/admin/plans/{plan_id}")]
async fn get_plan(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    plan_id: web::Path<String>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let plan = load_plan(pool.get_ref(), &plan_id).await?;
    Ok(HttpResponse::Ok().json(plan.view()))
}

/// Creates or updates a plan. Plans are operator-controlled: a control plane
/// maps its commercial tiers onto them, but fair use is always enforced here.
#[actix_web::put("/v1/admin/plans/{plan_id}")]
async fn put_plan(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    plan_id: web::Path<String>,
    body: web::Json<PlanUpdate>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let id = plans::validate_plan_id(&plan_id).map_err(ApiError::BadRequest)?;
    let existing = sqlx::query_as::<_, PlanRow>(&format!(
        "SELECT {PLAN_COLUMNS} FROM llm_plans WHERE id = $1"
    ))
    .bind(&id)
    .fetch_optional(pool.get_ref())
    .await
    .map_err(|error| internal(error, "load plan"))?;
    let defaults = PlanRow {
        id: id.clone(),
        label: id.clone(),
        daily_token_limit: 0,
        monthly_token_limit: 0,
        requests_per_minute: 0,
        max_tokens_per_request: 0,
        allowed_models: json!([]),
        prompt_micros_per_1k: 0,
        completion_micros_per_1k: 0,
        enabled: true,
    };
    let current = existing.unwrap_or(defaults);
    let label = body
        .label
        .clone()
        .unwrap_or(current.label)
        .trim()
        .to_owned();
    if label.is_empty() || label.chars().count() > plans::MAX_PLAN_LABEL_CHARS {
        return Err(ApiError::BadRequest(format!(
            "label must contain between 1 and {} characters",
            plans::MAX_PLAN_LABEL_CHARS
        )));
    }
    let daily = body.daily_token_limit.unwrap_or(current.daily_token_limit);
    let monthly = body
        .monthly_token_limit
        .unwrap_or(current.monthly_token_limit);
    let rate = body
        .requests_per_minute
        .unwrap_or(current.requests_per_minute);
    let max_tokens = body
        .max_tokens_per_request
        .unwrap_or(current.max_tokens_per_request);
    plans::validate_limits(daily, monthly, rate, max_tokens).map_err(ApiError::BadRequest)?;
    let allowed_models = body
        .allowed_models
        .clone()
        .unwrap_or_else(|| plans::allowed_models(&current.allowed_models));
    plans::validate_allowed_models(&allowed_models).map_err(ApiError::BadRequest)?;
    let prompt_rate = body
        .prompt_micros_per_1k
        .unwrap_or(current.prompt_micros_per_1k);
    let completion_rate = body
        .completion_micros_per_1k
        .unwrap_or(current.completion_micros_per_1k);
    if prompt_rate < 0 || completion_rate < 0 {
        return Err(ApiError::BadRequest(
            "cost rates must be zero or positive".to_owned(),
        ));
    }
    let enabled = body.enabled.unwrap_or(current.enabled);

    sqlx::query(
        "INSERT INTO llm_plans (id, label, daily_token_limit, monthly_token_limit, \
         requests_per_minute, max_tokens_per_request, allowed_models, prompt_micros_per_1k, \
         completion_micros_per_1k, enabled) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
         ON CONFLICT (id) DO UPDATE SET label = EXCLUDED.label, \
           daily_token_limit = EXCLUDED.daily_token_limit, \
           monthly_token_limit = EXCLUDED.monthly_token_limit, \
           requests_per_minute = EXCLUDED.requests_per_minute, \
           max_tokens_per_request = EXCLUDED.max_tokens_per_request, \
           allowed_models = EXCLUDED.allowed_models, \
           prompt_micros_per_1k = EXCLUDED.prompt_micros_per_1k, \
           completion_micros_per_1k = EXCLUDED.completion_micros_per_1k, \
           enabled = EXCLUDED.enabled, updated_at = now()",
    )
    .bind(&id)
    .bind(&label)
    .bind(daily)
    .bind(monthly)
    .bind(rate)
    .bind(max_tokens)
    .bind(json!(allowed_models))
    .bind(prompt_rate)
    .bind(completion_rate)
    .bind(enabled)
    .execute(pool.get_ref())
    .await
    .map_err(|error| internal(error, "store plan"))?;

    let plan = load_plan(pool.get_ref(), &id).await?;
    Ok(HttpResponse::Ok().json(plan.view()))
}

/// Entitlement resolution for a project: the assigned plan, whether the request
/// is served by the managed provider, and the remaining fair-use budgets.
#[actix_web::get("/v1/admin/projects/{project_id}/plan")]
async fn get_project_plan(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    project_id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let Some((assignment, plan)) = load_assignment(pool.get_ref(), *project_id).await? else {
        return Ok(HttpResponse::Ok().json(json!({
            "project_id": *project_id,
            "assigned": false,
            "managed": false,
            "plan": Value::Null,
        })));
    };
    let usage = usage_summary(pool.get_ref(), *project_id).await?;
    Ok(HttpResponse::Ok().json(json!({
        "project_id": *project_id,
        "assigned": true,
        "managed": assignment.managed,
        "plan": plan.view(),
        "model": if assignment.model_override.is_empty() { Value::Null } else { json!(assignment.model_override) },
        "entitlements": entitlements(&plan, &usage),
        "usage": usage,
    })))
}

#[actix_web::put("/v1/admin/projects/{project_id}/plan")]
async fn put_project_plan(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    project_id: web::Path<Uuid>,
    body: web::Json<ProjectPlanUpdate>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    let plan_id = plans::validate_plan_id(&body.plan_id).map_err(ApiError::BadRequest)?;
    let plan = load_plan(pool.get_ref(), &plan_id).await?;
    let model_override =
        plans::validate_model_override(body.model_override.as_deref().unwrap_or(""))
            .map_err(ApiError::BadRequest)?;
    if !model_override.is_empty() && !plan.allows_model(&model_override) {
        return Err(ApiError::BadRequest(
            QuotaError::ModelNotAllowed {
                model: model_override,
            }
            .message(),
        ));
    }
    let managed = body.managed.unwrap_or(false);
    if managed && app.managed_provider.is_none() {
        return Err(ApiError::Conflict(
            QuotaError::ManagedProviderUnavailable.message(),
        ));
    }
    sqlx::query(
        "INSERT INTO llm_project_plans (project_id, plan_id, model_override, managed) \
         VALUES ($1, $2, $3, $4) \
         ON CONFLICT (project_id) DO UPDATE SET plan_id = EXCLUDED.plan_id, \
           model_override = EXCLUDED.model_override, managed = EXCLUDED.managed, \
           updated_at = now()",
    )
    .bind(*project_id)
    .bind(&plan_id)
    .bind(&model_override)
    .bind(managed)
    .execute(pool.get_ref())
    .await
    .map_err(|error| internal(error, "assign plan"))?;
    let assignment = load_assignment(pool.get_ref(), *project_id).await?;
    let Some((assignment, plan)) = assignment else {
        return Err(ApiError::Internal(
            "Plan assignment vanished after insert".to_owned(),
        ));
    };
    let usage = usage_summary(pool.get_ref(), *project_id).await?;
    Ok(HttpResponse::Ok().json(json!({
        "project_id": *project_id,
        "assigned": true,
        "managed": assignment.managed,
        "plan": plan.view(),
        "model": if assignment.model_override.is_empty() { Value::Null } else { json!(assignment.model_override) },
        "entitlements": entitlements(&plan, &usage),
        "usage": usage,
    })))
}

#[actix_web::delete("/v1/admin/projects/{project_id}/plan")]
async fn delete_project_plan(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    project_id: web::Path<Uuid>,
) -> Result<HttpResponse, ApiError> {
    require_admin(&request, &app)?;
    sqlx::query("DELETE FROM llm_project_plans WHERE project_id = $1")
        .bind(*project_id)
        .execute(pool.get_ref())
        .await
        .map_err(|error| internal(error, "remove plan assignment"))?;
    Ok(HttpResponse::Ok().json(json!({
        "project_id": *project_id,
        "assigned": false,
        "managed": false,
        "plan": Value::Null,
    })))
}

async fn load_plan(pool: &PgPool, plan_id: &str) -> Result<PlanRow, ApiError> {
    sqlx::query_as::<_, PlanRow>(&format!(
        "SELECT {PLAN_COLUMNS} FROM llm_plans WHERE id = $1"
    ))
    .bind(plan_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| internal(error, "load plan"))?
    .ok_or_else(|| ApiError::NotFound(format!("Plan '{plan_id}' was not found")))
}

async fn load_assignment(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Option<(ProjectPlanRow, PlanRow)>, ApiError> {
    let assignment = sqlx::query_as::<_, ProjectPlanRow>(
        "SELECT project_id, plan_id, model_override, managed FROM llm_project_plans \
         WHERE project_id = $1",
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| internal(error, "load project plan"))?;
    match assignment {
        Some(assignment) => {
            let plan = load_plan(pool, &assignment.plan_id).await?;
            Ok(Some((assignment, plan)))
        }
        None => Ok(None),
    }
}

async fn usage_summary(pool: &PgPool, project_id: Uuid) -> Result<Value, ApiError> {
    let (today, month, cost) = sqlx::query_as::<_, (i64, i64, i64)>(
        "SELECT \
           COALESCE(SUM(total_tokens) FILTER (WHERE created_at >= date_trunc('day', now())), 0)::bigint, \
           COALESCE(SUM(total_tokens) FILTER (WHERE created_at >= date_trunc('month', now())), 0)::bigint, \
           COALESCE(SUM(cost_micros), 0)::bigint \
         FROM llm_usage WHERE project_id = $1 AND status = 'ok'",
    )
    .bind(project_id)
    .fetch_one(pool)
    .await
    .map_err(|error| internal(error, "summarize plan usage"))?;
    Ok(json!({
        "today_tokens": today,
        "month_tokens": month,
        "cost_micros": cost,
    }))
}

fn entitlements(plan: &PlanRow, usage: &Value) -> Value {
    let today = usage
        .get("today_tokens")
        .and_then(Value::as_i64)
        .unwrap_or_default();
    let month = usage
        .get("month_tokens")
        .and_then(Value::as_i64)
        .unwrap_or_default();
    let remaining = |limit: i64, used: i64| {
        if limit <= 0 {
            Value::Null
        } else {
            json!((limit - used).max(0))
        }
    };
    json!({
        "daily_token_limit": plan.daily_token_limit,
        "daily_tokens_remaining": remaining(plan.daily_token_limit, today),
        "monthly_token_limit": plan.monthly_token_limit,
        "monthly_tokens_remaining": remaining(plan.monthly_token_limit, month),
        "requests_per_minute": plan.requests_per_minute,
        "max_tokens_per_request": plan.max_tokens_per_request,
        "allowed_models": plans::allowed_models(&plan.allowed_models),
        "enabled": plan.enabled,
    })
}

/// Fixed-window request counter shared by every LLM Gateway instance. The
/// increment is atomic, so concurrent replicas cannot oversell a plan.
async fn enforce_rate_limit(
    pool: &PgPool,
    project_id: Uuid,
    plan: &PlanRow,
) -> Result<(), ApiError> {
    if plan.requests_per_minute <= 0 {
        return Ok(());
    }
    let window = format!("{} seconds", plans::RATE_LIMIT_WINDOW_SECONDS);
    let (count, retry_after) = sqlx::query_as::<_, (i32, i64)>(
        "INSERT INTO llm_rate_limits (project_id, scope, window_started_at, count) \
         VALUES ($1, 'requests', now(), 1) \
         ON CONFLICT (project_id, scope) DO UPDATE SET \
           window_started_at = CASE \
             WHEN llm_rate_limits.window_started_at <= now() - ($2::text)::interval \
             THEN now() ELSE llm_rate_limits.window_started_at END, \
           count = CASE \
             WHEN llm_rate_limits.window_started_at <= now() - ($2::text)::interval \
             THEN 1 ELSE llm_rate_limits.count + 1 END \
         RETURNING count, \
           GREATEST(0, CEIL(EXTRACT(EPOCH FROM (window_started_at + ($2::text)::interval - now()))))::bigint",
    )
    .bind(project_id)
    .bind(&window)
    .fetch_one(pool)
    .await
    .map_err(|error| internal(error, "enforce plan rate limit"))?;
    if count > plan.requests_per_minute {
        return Err(ApiError::Quota(format!(
            "{} Retry in {retry_after}s.",
            QuotaError::RateLimited { retry_after }.message()
        )));
    }
    Ok(())
}

async fn enforce_token_budgets(
    pool: &PgPool,
    project_id: Uuid,
    plan: &PlanRow,
) -> Result<(), ApiError> {
    if plan.daily_token_limit <= 0 && plan.monthly_token_limit <= 0 {
        return Ok(());
    }
    let usage = usage_summary(pool, project_id).await?;
    let today = usage
        .get("today_tokens")
        .and_then(Value::as_i64)
        .unwrap_or_default();
    let month = usage
        .get("month_tokens")
        .and_then(Value::as_i64)
        .unwrap_or_default();
    if plan.daily_token_limit > 0 && today >= plan.daily_token_limit {
        return Err(ApiError::Quota(
            QuotaError::DailyQuota {
                used: today,
                limit: plan.daily_token_limit,
            }
            .message(),
        ));
    }
    if plan.monthly_token_limit > 0 && month >= plan.monthly_token_limit {
        return Err(ApiError::Quota(
            QuotaError::MonthlyQuota {
                used: month,
                limit: plan.monthly_token_limit,
            }
            .message(),
        ));
    }
    Ok(())
}

#[actix_web::post("/v1/chat/completions")]
async fn chat_completions(
    request: HttpRequest,
    app: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    body: web::Json<ChatRequest>,
) -> Result<HttpResponse, ApiError> {
    let token = bearer(&request)
        .ok_or_else(|| ApiError::Unauthorized("Missing internal turn token".to_owned()))?;
    let claims = verify_turn(&app.signing_key, token)
        .map_err(|error| ApiError::Unauthorized(error.to_string()))?;
    let project_id = Uuid::parse_str(&claims.project_id)
        .map_err(|_| ApiError::Unauthorized("Invalid project claim".to_owned()))?;

    if !body.messages.is_array() || body.messages.as_array().is_some_and(Vec::is_empty) {
        return Err(ApiError::BadRequest(
            "messages must be a non-empty array".to_owned(),
        ));
    }
    if body
        .messages
        .as_array()
        .is_some_and(|messages| messages.len() > 200)
    {
        return Err(ApiError::BadRequest(
            "messages must contain at most 200 items".to_owned(),
        ));
    }

    let assignment = load_assignment(pool.get_ref(), project_id).await?;
    // A managed assignment is served by the operator's provider credentials;
    // everything else keeps the standalone bring-your-own-key behaviour.
    let (mut row, key) = match &assignment {
        Some((assignment, _)) if assignment.managed => {
            let managed = app.managed_provider.as_ref().ok_or_else(|| {
                ApiError::Conflict(QuotaError::ManagedProviderUnavailable.message())
            })?;
            (
                managed.provider_row(project_id, &assignment.model_override),
                managed.api_key.clone(),
            )
        }
        _ => {
            let row = load_provider(pool.get_ref(), project_id).await?;
            let key = provider_key(&app, &row)?;
            (row, key)
        }
    };
    if let Some((assignment, plan)) = &assignment {
        if !plan.enabled {
            return Err(ApiError::Forbidden(format!(
                "The plan '{}' is disabled for this deployment.",
                plan.id
            )));
        }
        if !assignment.managed && !assignment.model_override.is_empty() {
            row.model = assignment.model_override.clone();
        }
        if !plan.allows_model(&row.model) {
            return Err(ApiError::Forbidden(
                QuotaError::ModelNotAllowed {
                    model: row.model.clone(),
                }
                .message(),
            ));
        }
        enforce_rate_limit(pool.get_ref(), project_id, plan).await?;
        enforce_token_budgets(pool.get_ref(), project_id, plan).await?;
    } else if app.daily_token_limit > 0 {
        let used = sqlx::query_scalar::<_, i64>(
            "SELECT COALESCE(SUM(total_tokens), 0)::bigint FROM llm_usage \
             WHERE project_id = $1 AND status = 'ok' AND created_at >= date_trunc('day', now())",
        )
        .bind(project_id)
        .fetch_one(pool.get_ref())
        .await
        .map_err(|error| internal(error, "check daily quota"))?;
        if used >= app.daily_token_limit {
            return Err(ApiError::Quota(format!(
                "Daily token quota reached ({used}/{} tokens). It resets at midnight UTC.",
                app.daily_token_limit
            )));
        }
    }
    let max_tokens = assignment
        .as_ref()
        .map(|(_, plan)| plan.clamp_max_tokens(body.max_tokens))
        .unwrap_or(body.max_tokens);
    let started = Instant::now();
    let client = reqwest::Client::new();
    let result = providers::complete(
        &client,
        &row,
        key,
        &body.messages,
        &body.tools,
        body.temperature,
        max_tokens,
        app.request_timeout_seconds,
    )
    .await;
    let latency_ms = started.elapsed().as_millis() as i64;
    let plan_id = assignment
        .as_ref()
        .map(|(_, plan)| plan.id.clone())
        .unwrap_or_default();

    match result {
        Ok(mut value) => {
            let (prompt, completion, total) = providers::usage_from_response(&value);
            let cost = assignment
                .as_ref()
                .map(|(_, plan)| plans::cost_micros(plan, prompt, completion))
                .unwrap_or(0);
            record_usage(
                pool.get_ref(),
                project_id,
                &row,
                prompt,
                completion,
                total,
                latency_ms,
                "ok",
                &plan_id,
                cost,
            )
            .await;
            if let Some(object) = value.as_object_mut() {
                object.insert(
                    "iris".to_owned(),
                    json!({
                        "provider": row.provider,
                        "model": row.model,
                        "latency_ms": latency_ms,
                        "plan": if plan_id.is_empty() { Value::Null } else { json!(plan_id) },
                    }),
                );
            }
            Ok(HttpResponse::Ok().json(value))
        }
        Err(error) => {
            tracing::warn!(error = %error, project_id = %project_id, "provider request failed");
            record_usage(
                pool.get_ref(),
                project_id,
                &row,
                0,
                0,
                0,
                latency_ms,
                "error",
                &plan_id,
                0,
            )
            .await;
            Err(ApiError::Provider(error.client_message()))
        }
    }
}

async fn load_provider(pool: &PgPool, project_id: Uuid) -> Result<ProviderRow, ApiError> {
    sqlx::query_as::<_, ProviderRow>(
        "SELECT project_id, provider, base_url, model, api_key_enc, temperature, max_tokens \
         FROM llm_provider_configs WHERE project_id = $1",
    )
    .bind(project_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| internal(error, "load provider config"))?
    .ok_or_else(|| {
        ApiError::Conflict("No LLM provider is configured for this project yet".to_owned())
    })
}

fn provider_key(app: &AppConfig, row: &ProviderRow) -> Result<Option<String>, ApiError> {
    match row.api_key_enc.as_deref() {
        Some(encrypted) => decrypt_secret(&app.encryption_key, encrypted)
            .map(Some)
            .map_err(|error| ApiError::Internal(error.to_string())),
        None => Ok(None),
    }
}

fn require_admin(request: &HttpRequest, app: &AppConfig) -> Result<(), ApiError> {
    let supplied = request
        .headers()
        .get("x-llm-admin-token")
        .and_then(|value| value.to_str().ok())
        .or_else(|| bearer(request))
        .unwrap_or_default();
    if !constant_time_eq(supplied.as_bytes(), app.admin_token.as_bytes()) {
        return Err(ApiError::Unauthorized("Invalid LLM admin token".to_owned()));
    }
    Ok(())
}

fn bearer(request: &HttpRequest) -> Option<&str> {
    request
        .headers()
        .get("Authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|value| !value.is_empty())
}

#[allow(clippy::too_many_arguments)]
async fn record_usage(
    pool: &PgPool,
    project_id: Uuid,
    row: &ProviderRow,
    prompt_tokens: i32,
    completion_tokens: i32,
    total_tokens: i32,
    latency_ms: i64,
    status: &str,
    plan_id: &str,
    cost_micros: i64,
) {
    if let Err(error) = sqlx::query(
        "INSERT INTO llm_usage \
         (project_id, provider, model, prompt_tokens, completion_tokens, total_tokens, \
          latency_ms, status, plan_id, cost_micros) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(project_id)
    .bind(&row.provider)
    .bind(&row.model)
    .bind(prompt_tokens)
    .bind(completion_tokens)
    .bind(total_tokens)
    .bind(latency_ms)
    .bind(status)
    .bind(plan_id)
    .bind(cost_micros)
    .execute(pool)
    .await
    {
        tracing::warn!(error = %error, "failed to record LLM usage");
    }
}

fn internal(error: sqlx::Error, context: &str) -> ApiError {
    tracing::error!(error = %error, context, "database operation failed");
    ApiError::Internal(error.to_string())
}
