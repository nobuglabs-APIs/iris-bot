use super::EngineRuntime;
use quickbit_engine::Signal;
use serde_json::{json, Value};
use sqlx::{postgres::PgPool, FromRow};
use std::time::Duration;
use uuid::Uuid;

#[derive(FromRow)]
struct QueueItem {
    id: Uuid,
    engine_project_id: Uuid,
    source: String,
    payload: Value,
}

pub fn start(pool: PgPool, runtime: actix_web::web::Data<EngineRuntime>, concurrency: usize) {
    for worker_id in 0..concurrency {
        let pool = pool.clone();
        let runtime = runtime.clone();
        actix_web::rt::spawn(async move {
            tracing::info!(worker_id, "engine signal worker started");
            loop {
                match claim_next(&pool).await {
                    Ok(Some(item)) => process_item(&pool, runtime.as_ref(), item).await,
                    Ok(None) => tokio::time::sleep(Duration::from_millis(300)).await,
                    Err(error) => {
                        tracing::error!(worker_id, error = %error, "failed to claim engine signal");
                        tokio::time::sleep(Duration::from_secs(2)).await;
                    }
                }
            }
        });
    }
}

async fn claim_next(pool: &PgPool) -> Result<Option<QueueItem>, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let item = sqlx::query_as::<_, QueueItem>(
        "SELECT id, engine_project_id, source, payload FROM engine_signals \
         WHERE status = 'queued' ORDER BY created_at LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(&mut *transaction)
    .await?;

    if let Some(item) = &item {
        sqlx::query(
            "UPDATE engine_signals SET status = 'processing', updated_at = now() WHERE id = $1",
        )
        .bind(item.id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(item)
}

async fn process_item(pool: &PgPool, runtime: &EngineRuntime, item: QueueItem) {
    let mut signal = match serde_json::from_value::<Signal>(item.payload.clone()) {
        Ok(signal) => signal,
        Err(error) => {
            mark_failed(pool, item.id, format!("Invalid stored signal: {error}")).await;
            return;
        }
    };
    signal.source = item.source;
    let signal = runtime.process(signal).await;
    let status = if signal.valid { "processed" } else { "invalid" };
    let error = (!signal.valid).then(|| signal.validation_errors.join(" "));
    let mut payload = serde_json::to_value(&signal).unwrap_or_else(|_| json!({}));
    if let Some(object) = payload.as_object_mut() {
        object.insert("id".to_owned(), json!(item.id));
        object.insert(
            "engine_project_id".to_owned(),
            json!(item.engine_project_id),
        );
    }

    if let Err(db_error) = sqlx::query(
        "UPDATE engine_signals SET status = $2, payload = $3, error = $4, \
         processed_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(item.id)
    .bind(status)
    .bind(payload)
    .bind(error)
    .execute(pool)
    .await
    {
        tracing::error!(signal_id = %item.id, error = %db_error, "failed to save engine signal result");
    }
}

async fn mark_failed(pool: &PgPool, id: Uuid, reason: String) {
    if let Err(error) = sqlx::query(
        "UPDATE engine_signals SET status = 'failed', error = $2, \
         processed_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(reason)
    .execute(pool)
    .await
    {
        tracing::error!(signal_id = %id, error = %error, "failed to mark engine signal as failed");
    }
}
