use crate::{error::GatewayError, models::ProjectRow};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

const WINDOW_SECONDS: i64 = 60;

/// Durable fixed-window chat rate limiting. A project bucket protects the
/// whole project; a hashed visitor bucket prevents one visitor from consuming
/// the entire project budget. Both are stored in PostgreSQL so multiple
/// Gateway instances share the same counters.
pub async fn enforce(
    pool: &PgPool,
    project: &ProjectRow,
    visitor_id: Option<&str>,
) -> Result<(), GatewayError> {
    check(
        pool,
        project.id,
        "chat",
        project.chat_rate_limit_per_minute,
        "The project chat rate limit was reached. Try again shortly.",
    )
    .await?;

    if let Some(visitor) = visitor_id.map(str::trim).filter(|value| !value.is_empty()) {
        let digest = Sha256::digest(visitor.as_bytes());
        let hash = digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        check(
            pool,
            project.id,
            &format!("visitor:{hash}"),
            project.visitor_rate_limit_per_minute,
            "The visitor chat rate limit was reached. Try again shortly.",
        )
        .await?;
    }
    Ok(())
}

async fn check(
    pool: &PgPool,
    project_id: uuid::Uuid,
    scope: &str,
    limit: i32,
    message: &str,
) -> Result<(), GatewayError> {
    let row = sqlx::query_as::<_, (i32, i64)>(
        "INSERT INTO gateway_rate_limits (project_id, scope, window_started_at, count) \
         VALUES ($1, $2, now(), 1) \
         ON CONFLICT (project_id, scope) DO UPDATE SET \
           count = CASE WHEN gateway_rate_limits.window_started_at <= now() - make_interval(secs => $3) \
                        THEN 1 ELSE gateway_rate_limits.count + 1 END, \
           window_started_at = CASE WHEN gateway_rate_limits.window_started_at <= now() - make_interval(secs => $3) \
                                    THEN now() ELSE gateway_rate_limits.window_started_at END \
         RETURNING count, \
           GREATEST(0, EXTRACT(EPOCH FROM (window_started_at + make_interval(secs => $3) - now())))::bigint",
    )
    .bind(project_id)
    .bind(scope)
    .bind(WINDOW_SECONDS as f64)
    .fetch_one(pool)
    .await
    .map_err(|error| GatewayError::internal(error, "update chat rate limit"))?;

    if row.0 > limit {
        return Err(GatewayError::TooManyRequests {
            retry_after: row.1.max(1),
            message: message.to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_is_one_minute() {
        assert_eq!(super::WINDOW_SECONDS, 60);
    }
}
