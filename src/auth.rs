use crate::{config::AppConfig, error::ApiError};
use actix_web::HttpRequest;
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Deserialize)]
struct Claims {
    sub: String,
}

pub async fn current_user_id(
    request: &HttpRequest,
    pool: &PgPool,
    config: &AppConfig,
) -> Result<Uuid, ApiError> {
    let authorization = request
        .headers()
        .get("Authorization")
        .and_then(|header| header.to_str().ok())
        .ok_or_else(|| ApiError::Unauthorized("Missing authorization header".to_owned()))?;

    let (scheme, token) = authorization
        .split_once(' ')
        .ok_or_else(|| ApiError::Unauthorized("Missing authorization header".to_owned()))?;

    if !scheme.eq_ignore_ascii_case("Bearer") || token.trim().is_empty() {
        return Err(ApiError::Unauthorized(
            "Missing authorization header".to_owned(),
        ));
    }

    let mut validation = Validation::new(config.jwt_algorithm);
    validation.leeway = 0;
    let claims = decode::<Claims>(
        token,
        &DecodingKey::from_secret(config.jwt_secret.as_bytes()),
        &validation,
    )
    .map_err(|_| ApiError::Unauthorized("Invalid token".to_owned()))?
    .claims;

    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| ApiError::Unauthorized("Invalid token".to_owned()))?;
    let email_verified =
        sqlx::query_scalar::<_, bool>("SELECT email_verified FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| ApiError::Unauthorized("User not found".to_owned()))?;

    if config.email_verify_required && !email_verified {
        return Err(ApiError::Forbidden(
            "Email not verified. Please check your inbox.".to_owned(),
        ));
    }

    Ok(user_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::AppConfig, error::ApiError};
    use actix_web::test as actix_test;
    use jsonwebtoken::{encode, EncodingKey, Header};
    use serde::Serialize;
    use sqlx::postgres::PgPoolOptions;

    #[derive(Serialize)]
    struct TestClaims {
        sub: String,
        exp: usize,
    }

    fn config() -> AppConfig {
        AppConfig {
            database_url: "postgresql://unused".to_owned(),
            jwt_secret: "test-secret".to_owned(),
            jwt_algorithm: jsonwebtoken::Algorithm::HS256,
            email_verify_required: true,
            cors_origins: vec!["*".to_owned()],
            host: "127.0.0.1".to_owned(),
            port: 8081,
        }
    }

    fn pool() -> PgPool {
        PgPoolOptions::new()
            .connect_lazy("postgresql://postgres:postgres@localhost:5432/unused")
            .expect("valid lazy database URL")
    }

    #[actix_web::test]
    async fn missing_bearer_token_is_rejected_without_database_access() {
        let request = actix_test::TestRequest::default().to_http_request();
        let error = current_user_id(&request, &pool(), &config())
            .await
            .unwrap_err();

        assert!(matches!(
            error,
            ApiError::Unauthorized(detail) if detail == "Missing authorization header"
        ));
    }

    #[actix_web::test]
    async fn invalid_bearer_token_is_rejected_without_database_access() {
        let request = actix_test::TestRequest::default()
            .insert_header(("Authorization", "Bearer invalid"))
            .to_http_request();
        let error = current_user_id(&request, &pool(), &config())
            .await
            .unwrap_err();

        assert!(matches!(
            error,
            ApiError::Unauthorized(detail) if detail == "Invalid token"
        ));
    }

    #[test]
    fn token_claims_are_compatible_with_python_subject_and_exp() {
        let subject = Uuid::new_v4();
        let token = encode(
            &Header::default(),
            &TestClaims {
                sub: subject.to_string(),
                exp: 2_000_000_000,
            },
            &EncodingKey::from_secret(b"test-secret"),
        )
        .unwrap();

        let claims = decode::<Claims>(
            &token,
            &DecodingKey::from_secret(b"test-secret"),
            &Validation::new(jsonwebtoken::Algorithm::HS256),
        )
        .unwrap()
        .claims;
        assert_eq!(claims.sub, subject.to_string());
    }
}
