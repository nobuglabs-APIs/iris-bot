use quickbit_engine::{relate_signals, CaseAggregate, CaseSummary, Signal};
use serde_json::Value;
use sqlx::{postgres::PgPool, FromRow};
use std::time::Duration;
use uuid::Uuid;

const MAX_RELATIONSHIP_SAMPLE: usize = 128;

#[derive(FromRow)]
struct RefreshJob {
    id: Uuid,
    engine_project_id: Uuid,
}

#[derive(FromRow)]
struct RefreshCase {
    id: Uuid,
    cluster_id: Uuid,
    summary: Value,
}

#[derive(FromRow)]
struct RefreshSignal {
    id: Uuid,
    payload: Value,
    created_at: chrono::DateTime<chrono::Utc>,
}

pub fn start(pool: PgPool) {
    actix_web::rt::spawn(async move {
        tracing::info!("engine intelligence refresh worker started");
        loop {
            match claim_next(&pool).await {
                Ok(Some(job)) => process_job(&pool, job).await,
                Ok(None) => tokio::time::sleep(Duration::from_millis(500)).await,
                Err(error) => {
                    tracing::error!(%error, "failed to claim intelligence refresh job");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    });
}

async fn claim_next(pool: &PgPool) -> Result<Option<RefreshJob>, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let job = sqlx::query_as::<_, RefreshJob>(
        "SELECT id, engine_project_id FROM engine_intelligence_refresh_jobs \
         WHERE status = 'queued' ORDER BY created_at, id LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .fetch_optional(&mut *transaction)
    .await?;
    if let Some(job) = &job {
        sqlx::query(
            "UPDATE engine_intelligence_refresh_jobs SET status = 'processing', updated_at = now() \
             WHERE id = $1",
        )
        .bind(job.id)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;
    Ok(job)
}

async fn process_job(pool: &PgPool, job: RefreshJob) {
    if let Err(error) = rebuild_project_cases(pool, job.engine_project_id).await {
        tracing::error!(job_id = %job.id, project_id = %job.engine_project_id, %error, "intelligence refresh failed");
        let _ = sqlx::query(
            "UPDATE engine_intelligence_refresh_jobs SET status = 'failed', error = $2, updated_at = now() WHERE id = $1",
        )
        .bind(job.id)
        .bind("Failed to rebuild Engine case projections")
        .execute(pool)
        .await;
        return;
    }
    if let Err(error) = sqlx::query(
        "UPDATE engine_intelligence_refresh_jobs SET status = 'completed', error = NULL, updated_at = now() WHERE id = $1",
    )
    .bind(job.id)
    .execute(pool)
    .await
    {
        tracing::error!(job_id = %job.id, %error, "could not complete intelligence refresh job");
    }
}

async fn rebuild_project_cases(pool: &PgPool, engine_project_id: Uuid) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(engine_project_id.to_string())
        .execute(&mut *transaction)
        .await?;

    let cases = sqlx::query_as::<_, RefreshCase>(
        "SELECT id, cluster_id, summary FROM engine_cases \
         WHERE engine_project_id = $1 ORDER BY cluster_id, id FOR UPDATE",
    )
    .bind(engine_project_id)
    .fetch_all(&mut *transaction)
    .await?;

    for case in cases {
        let previous = serde_json::from_value::<CaseSummary>(case.summary)
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        let signals = sqlx::query_as::<_, RefreshSignal>(
            "SELECT s.id, s.payload, s.created_at FROM engine_signals s \
             JOIN engine_signal_clusters isc ON isc.signal_id = s.id \
             AND isc.engine_project_id = s.engine_project_id \
             WHERE isc.engine_project_id = $1 AND isc.cluster_id = $2 \
             ORDER BY s.created_at, s.id",
        )
        .bind(engine_project_id)
        .bind(case.cluster_id)
        .fetch_all(&mut *transaction)
        .await?;

        let mut parsed = Vec::with_capacity(signals.len());
        let mut aggregate = CaseAggregate::new(case.id.to_string());
        for row in signals {
            let signal = serde_json::from_value::<Signal>(row.payload)
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
            aggregate.record_signal_at(&signal, row.created_at.timestamp_millis());
            parsed.push((row.id, signal, row.created_at.timestamp_millis()));
        }
        if parsed.is_empty() {
            return Err(sqlx::Error::Protocol(
                "case has no associated signals during intelligence refresh".to_owned(),
            ));
        }
        // Rebuild aggregate scores from every signal, but bound pairwise
        // relationship work for large historical cases. Evenly spaced indices
        // retain coverage across the case timeline while keeping each case at
        // no more than 8,128 relationship comparisons.
        let sample = relationship_sample_indices(parsed.len());
        for left in 0..sample.len() {
            for right in (left + 1)..sample.len() {
                let left_index = sample[left];
                let right_index = sample[right];
                let (relationship, semantic) = relate_signals(
                    &parsed[left_index].0.to_string(),
                    &parsed[left_index].1,
                    parsed[left_index].2,
                    &parsed[right_index].0.to_string(),
                    &parsed[right_index].1,
                    parsed[right_index].2,
                );
                aggregate.record_relationship(relationship, semantic);
            }
        }

        if let Some(summary) = aggregate.summarize(Some(&previous)) {
            let summary = serde_json::to_value(summary)
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
            let aggregate = serde_json::to_value(aggregate)
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
            sqlx::query(
                "UPDATE engine_cases SET summary = $2, aggregate = $3, updated_at = now() \
                 WHERE id = $1 AND engine_project_id = $4",
            )
            .bind(case.id)
            .bind(summary)
            .bind(aggregate)
            .bind(engine_project_id)
            .execute(&mut *transaction)
            .await?;
        }
    }

    transaction.commit().await
}

fn relationship_sample_indices(length: usize) -> Vec<usize> {
    if length <= MAX_RELATIONSHIP_SAMPLE {
        return (0..length).collect();
    }
    (0..MAX_RELATIONSHIP_SAMPLE)
        .map(|index| index * (length - 1) / (MAX_RELATIONSHIP_SAMPLE - 1))
        .collect()
}
