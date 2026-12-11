use actix_web::{http::StatusCode, HttpResponse, ResponseError};
use serde_json::json;
use std::fmt;

#[derive(Debug)]
pub enum GatewayError {
    Unauthorized(String),
    Forbidden(String),
    BadRequest(String),
    NotFound(String),
    TooManyRequests { retry_after: i64, message: String },
    Upstream(String),
    Internal(String),
}

impl GatewayError {
    pub fn internal(error: impl fmt::Display, context: &str) -> Self {
        tracing::error!(error = %error, context, "gateway operation failed");
        Self::Internal(error.to_string())
    }
}

impl fmt::Display for GatewayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized(message)
            | Self::Forbidden(message)
            | Self::BadRequest(message)
            | Self::NotFound(message)
            | Self::Upstream(message)
            | Self::Internal(message) => formatter.write_str(message),
            Self::TooManyRequests { message, .. } => formatter.write_str(message),
        }
    }
}

impl ResponseError for GatewayError {
    fn status_code(&self) -> StatusCode {
        match self {
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::TooManyRequests { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::Upstream(_) => StatusCode::BAD_GATEWAY,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn error_response(&self) -> HttpResponse {
        let code = match self {
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::BadRequest(_) => "invalid_request",
            Self::NotFound(_) => "not_found",
            Self::TooManyRequests { .. } => "rate_limited",
            Self::Upstream(_) => "upstream_error",
            Self::Internal(_) => "internal_error",
        };
        let message = match self {
            Self::Internal(_) => "Internal error".to_owned(),
            Self::Upstream(_) => "An upstream service request failed".to_owned(),
            other => other.to_string(),
        };
        let mut response = HttpResponse::build(self.status_code()).json(json!({
            "error": { "code": code, "message": message }
        }));
        if let Self::TooManyRequests { retry_after, .. } = self {
            if let Ok(value) = actix_web::http::header::HeaderValue::from_str(
                &(*retry_after).max(0).to_string().as_str(),
            ) {
                response
                    .headers_mut()
                    .insert(actix_web::http::header::RETRY_AFTER, value);
            }
        }
        response
    }
}
