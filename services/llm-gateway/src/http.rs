use crate::{
    config::Config as AppConfig,
    models::{
        default_base_url, normalize_provider, ChatRequest, ConfigUpdate, ProviderRow, TestRequest,
    },
    providers,
};
use actix_web::{web, HttpRequest, HttpResponse, ResponseError};
use iris_bot_internal::{constant_time_eq, decrypt_secret, encrypt_secret, verify_turn};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::{fmt, time::Instant};
use uuid::Uuid;

#[derive(Debug)]
pub enum ApiError {
    Unauthorized(String),
    BadRequest(String),
    Conflict(String),
    Provider(String),
    Quota(String),
    Internal(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized(message)
            | Self::BadRequest(message)
            | Self::Conflict(message)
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
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Provider(_) => StatusCode::BAD_GATEWAY,
            Self::Quota(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn error_response(&self) -> HttpResponse {
        let code = match self {
            Self::Unauthorized(_) => "unauthorized",
            Self::BadRequest(_) => "invalid_request",
            Self::Conflict(_) => "conflict",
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

    Ok(HttpResponse::Ok().json(json!({
        "project_id": project_id,
        "today_tokens": today_tokens,
        "total_tokens": total_tokens,
        "requests": requests,
        "daily_limit": app.daily_token_limit,
        "daily": daily.into_iter().map(|(day, tokens)| json!({"day": day, "tokens": tokens})).collect::<Vec<_>>(),
    })))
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

    let row = load_provider(pool.get_ref(), project_id).await?;
    if app.daily_token_limit > 0 {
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
    let key = provider_key(&app, &row)?;
    let started = Instant::now();
    let client = reqwest::Client::new();
    let result = providers::complete(
        &client,
        &row,
        key,
        &body.messages,
        &body.tools,
        body.temperature,
        body.max_tokens,
        app.request_timeout_seconds,
    )
    .await;
    let latency_ms = started.elapsed().as_millis() as i64;

    match result {
        Ok(mut value) => {
            let (prompt, completion, total) = providers::usage_from_response(&value);
            record_usage(
                pool.get_ref(),
                project_id,
                &row,
                prompt,
                completion,
                total,
                latency_ms,
                "ok",
            )
            .await;
            if let Some(object) = value.as_object_mut() {
                object.insert(
                    "iris".to_owned(),
                    json!({
                        "provider": row.provider,
                        "model": row.model,
                        "latency_ms": latency_ms,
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

async fn record_usage(
    pool: &PgPool,
    project_id: Uuid,
    row: &ProviderRow,
    prompt_tokens: i32,
    completion_tokens: i32,
    total_tokens: i32,
    latency_ms: i64,
    status: &str,
) {
    if let Err(error) = sqlx::query(
        "INSERT INTO llm_usage \
         (project_id, provider, model, prompt_tokens, completion_tokens, total_tokens, latency_ms, status) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(project_id)
    .bind(&row.provider)
    .bind(&row.model)
    .bind(prompt_tokens)
    .bind(completion_tokens)
    .bind(total_tokens)
    .bind(latency_ms)
    .bind(status)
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
