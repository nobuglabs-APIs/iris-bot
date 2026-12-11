use super::EngineRuntime;
use iris_bot_engine::{
    best_cluster_with_members, relate_signals, update_centroid, CaseAggregate, CaseSummary,
    ClusterCandidate, Signal,
};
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
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(FromRow)]
struct ClusterRow {
    id: Uuid,
    centroid: Value,
    signal_count: i32,
}

#[derive(FromRow)]
struct ClusterMemberRow {
    cluster_id: Uuid,
    payload: Value,
}

#[derive(FromRow)]
struct ExistingCase {
    id: Uuid,
    summary: Value,
    aggregate: Value,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(FromRow)]
struct RelatedSignal {
    id: Uuid,
    payload: Value,
    created_at: chrono::DateTime<chrono::Utc>,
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
        "SELECT id, engine_project_id, source, payload, created_at FROM engine_signals \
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
    signal.source = item.source.clone();
    let signal = runtime.process(signal).await;
    if let Err(error) =
        persist_result(pool, &item, &signal, runtime.cluster_similarity_threshold()).await
    {
        tracing::error!(signal_id = %item.id, error = %error, "failed to persist engine signal result");
        mark_failed(
            pool,
            item.id,
            "Failed to persist processed signal".to_owned(),
        )
        .await;
    }
}

async fn persist_result(
    pool: &PgPool,
    item: &QueueItem,
    signal: &Signal,
    cluster_similarity_threshold: f64,
) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let assignment = if signal.valid {
        assign_cluster(&mut transaction, item, signal, cluster_similarity_threshold).await?
    } else {
        None
    };

    let status = if signal.valid { "processed" } else { "invalid" };
    let error = (!signal.valid).then(|| signal.validation_errors.join(" "));
    let mut payload = serde_json::to_value(signal).unwrap_or_else(|_| json!({}));
    if let Some(object) = payload.as_object_mut() {
        object.insert("id".to_owned(), json!(item.id));
        object.insert(
            "engine_project_id".to_owned(),
            json!(item.engine_project_id),
        );
    }

    sqlx::query(
        "UPDATE engine_signals SET status = $2, payload = $3, error = $4, \
         processed_at = now(), updated_at = now() WHERE id = $1",
    )
    .bind(item.id)
    .bind(status)
    .bind(payload)
    .bind(error)
    .execute(&mut *transaction)
    .await?;

    if let Some((cluster_id, newly_associated)) = assignment {
        if newly_associated {
            sqlx::query(
                "INSERT INTO engine_signal_clusters (signal_id, engine_project_id, cluster_id) \
                 VALUES ($1, $2, $3) ON CONFLICT (signal_id) DO NOTHING",
            )
            .bind(item.id)
            .bind(item.engine_project_id)
            .bind(cluster_id)
            .execute(&mut *transaction)
            .await?;
        }
        refresh_case(
            &mut transaction,
            item.engine_project_id,
            cluster_id,
            item.id,
            signal,
            newly_associated,
            item.created_at.timestamp_millis(),
        )
        .await?;
    }

    transaction.commit().await?;
    Ok(())
}

async fn assign_cluster(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    item: &QueueItem,
    signal: &Signal,
    cluster_similarity_threshold: f64,
) -> Result<Option<(Uuid, bool)>, sqlx::Error> {
    // The lock serializes cluster assignment and case aggregation for one
    // project while allowing unrelated projects to process concurrently.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(item.engine_project_id.to_string())
        .execute(&mut **transaction)
        .await?;

    // Recovery/retries must not add a signal to a cluster twice.
    let existing_cluster = sqlx::query_scalar::<_, Uuid>(
        "SELECT cluster_id FROM engine_signal_clusters WHERE signal_id = $1",
    )
    .bind(item.id)
    .fetch_optional(&mut **transaction)
    .await?;
    if existing_cluster.is_some() {
        return Ok(existing_cluster.map(|cluster_id| (cluster_id, false)));
    }

    let rows = sqlx::query_as::<_, ClusterRow>(
        "SELECT id, centroid, signal_count FROM engine_clusters \
         WHERE engine_project_id = $1 ORDER BY created_at, id",
    )
    .bind(item.engine_project_id)
    .fetch_all(&mut **transaction)
    .await?;
    let member_rows = sqlx::query_as::<_, ClusterMemberRow>(
        "SELECT isc.cluster_id, jsonb_build_object( \
             'content', s.payload->'content', 'embedding', s.payload->'embedding', \
             'category', s.payload->'category', 'intent', s.payload->'intent', \
             'failure_mode', s.payload->'failure_mode', 'signal_type', s.payload->'signal_type' \
         ) AS payload FROM engine_signal_clusters isc \
         JOIN engine_signals s ON s.id = isc.signal_id \
         AND s.engine_project_id = isc.engine_project_id \
         WHERE isc.engine_project_id = $1 ORDER BY isc.cluster_id, s.created_at, s.id",
    )
    .bind(item.engine_project_id)
    .fetch_all(&mut **transaction)
    .await?;
    let mut members = std::collections::HashMap::<String, Vec<Signal>>::new();
    for row in member_rows {
        let member = serde_json::from_value::<Signal>(row.payload)
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        members
            .entry(row.cluster_id.to_string())
            .or_default()
            .push(member);
    }
    let mut candidate_ids = std::collections::HashMap::new();
    let mut candidates = rows
        .into_iter()
        .map(|row| {
            let id = row.id;
            let candidate_id = id.to_string();
            candidate_ids.insert(candidate_id.clone(), id);
            ClusterCandidate {
                id: candidate_id,
                centroid: serde_json::from_value(row.centroid).unwrap_or_default(),
                signal_count: usize::try_from(row.signal_count).unwrap_or_default(),
            }
        })
        .collect::<Vec<_>>();

    if let Some(best) =
        best_cluster_with_members(signal, &candidates, &members, cluster_similarity_threshold)
    {
        if let Some(candidate) = candidates
            .iter_mut()
            .find(|entry| entry.id == best.cluster_id)
        {
            if update_centroid(candidate, signal) {
                let cluster_id = *candidate_ids
                    .get(&candidate.id)
                    .expect("cluster candidate IDs are loaded from UUID rows");
                let centroid =
                    serde_json::to_value(&candidate.centroid).unwrap_or_else(|_| json!([]));
                sqlx::query(
                    "UPDATE engine_clusters SET centroid = $2, signal_count = $3, \
                     semantic_score = GREATEST(semantic_score, $4), updated_at = now(), last_seen = now() \
                     WHERE id = $1 AND engine_project_id = $5",
                )
                .bind(cluster_id)
                .bind(centroid)
                .bind(i32::try_from(candidate.signal_count).unwrap_or(i32::MAX))
                .bind(best.similarity)
                .bind(item.engine_project_id)
                .execute(&mut **transaction)
                .await?;
                return Ok(Some((cluster_id, true)));
            }
        }
    }

    let cluster_id = Uuid::new_v4();
    let centroid = serde_json::to_value(&signal.embedding).unwrap_or_else(|_| json!([]));
    sqlx::query(
        "INSERT INTO engine_clusters \
         (id, engine_project_id, centroid, signal_count, semantic_score) \
         VALUES ($1, $2, $3, 1, 0.5)",
    )
    .bind(cluster_id)
    .bind(item.engine_project_id)
    .bind(centroid)
    .execute(&mut **transaction)
    .await?;
    Ok(Some((cluster_id, true)))
}

async fn refresh_case(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    engine_project_id: Uuid,
    cluster_id: Uuid,
    signal_id: Uuid,
    signal: &Signal,
    newly_associated: bool,
    created_at_ms: i64,
) -> Result<(), sqlx::Error> {
    let existing = sqlx::query_as::<_, ExistingCase>(
        "SELECT id, summary, aggregate, created_at, updated_at FROM engine_cases WHERE cluster_id = $1 FOR UPDATE",
    )
    .bind(cluster_id)
    .fetch_optional(&mut **transaction)
    .await?;
    let previous = existing
        .as_ref()
        .map(|case| {
            serde_json::from_value::<CaseSummary>(case.summary.clone())
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))
        })
        .transpose()?;
    let case_id = existing
        .as_ref()
        .map(|case| case.id)
        .unwrap_or_else(Uuid::new_v4);
    let mut aggregate = existing
        .as_ref()
        .map(|case| {
            serde_json::from_value::<CaseAggregate>(case.aggregate.clone())
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))
        })
        .transpose()?
        .unwrap_or_else(|| CaseAggregate::new(case_id.to_string()));
    aggregate.set_id_if_empty(case_id.to_string());
    if let Some(existing) = existing.as_ref() {
        aggregate.set_time_bounds_if_missing(
            existing.created_at.timestamp_millis(),
            existing.updated_at.timestamp_millis(),
        );
    }

    if !newly_associated {
        if let Some(previous) = previous.as_ref() {
            if aggregate.signal_count() == 0 && previous.total_signals > 0 {
                return Err(sqlx::Error::Protocol(
                    "case aggregate is missing for an existing case".to_owned(),
                ));
            }
            return Ok(());
        }
    } else {
        aggregate.record_signal_at(signal, created_at_ms);
        let related_signals = sqlx::query_as::<_, RelatedSignal>(
            "SELECT s.id, s.payload, s.created_at FROM engine_signals s \
             JOIN engine_signal_clusters isc ON isc.signal_id = s.id \
             AND isc.engine_project_id = s.engine_project_id \
             WHERE isc.engine_project_id = $1 AND isc.cluster_id = $2 AND s.id <> $3 \
             ORDER BY s.created_at, s.id",
        )
        .bind(engine_project_id)
        .bind(cluster_id)
        .bind(signal_id)
        .fetch_all(&mut **transaction)
        .await?;
        let signal_id = signal_id.to_string();
        for related in related_signals {
            let Ok(previous_signal) = serde_json::from_value::<Signal>(related.payload) else {
                continue;
            };
            let (relationship, semantic) = relate_signals(
                &related.id.to_string(),
                &previous_signal,
                related.created_at.timestamp_millis(),
                &signal_id,
                signal,
                created_at_ms,
            );
            aggregate.record_relationship(relationship, semantic);
        }
    }

    let Some(case_summary) = aggregate.summarize(previous.as_ref()) else {
        return Ok(());
    };
    let summary = serde_json::to_value(&case_summary)
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
    let aggregate_json =
        serde_json::to_value(&aggregate).map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
    let title = summary
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Untagged")
        .to_owned();

    sqlx::query(
        "INSERT INTO engine_cases (id, engine_project_id, cluster_id, summary, aggregate) \
         VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (cluster_id) DO UPDATE SET summary = EXCLUDED.summary, \
         aggregate = EXCLUDED.aggregate, updated_at = now()",
    )
    .bind(case_id)
    .bind(engine_project_id)
    .bind(cluster_id)
    .bind(summary)
    .bind(aggregate_json)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "UPDATE engine_clusters SET title = $2, updated_at = now() \
         WHERE id = $1 AND engine_project_id = $3",
    )
    .bind(cluster_id)
    .bind(title)
    .bind(engine_project_id)
    .execute(&mut **transaction)
    .await?;
    Ok(())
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
