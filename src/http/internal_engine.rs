use crate::config::AppConfig;
use actix_web::{post, web, HttpRequest, HttpResponse};
use iris_bot_engine::{process_with_llm, LlmClient, Signal};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::{env, str::FromStr};
use uuid::Uuid;

pub(crate) struct EngineRuntime {
    llm: LlmClient,
    mode: String,
    cluster_similarity_threshold: f64,
    embedding_service: Option<EmbeddingService>,
}

struct EmbeddingService {
    url: String,
    token: String,
    client: reqwest::Client,
}

#[derive(Serialize)]
struct EmbeddingRequest<'a> {
    text: &'a str,
}

#[derive(Deserialize)]
struct EmbeddingResponse {
    embedding: Vec<f64>,
}

impl EngineRuntime {
    pub(crate) fn from_env(config: &AppConfig) -> std::io::Result<Self> {
        let embedding_service = match (
            config.embedding_service_url.as_deref(),
            config.engine_embedding_token.as_deref(),
        ) {
            (Some(url), Some(token)) => Some(EmbeddingService {
                url: url.to_owned(),
                token: token.to_owned(),
                client: reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(5))
                    .build()
                    .map_err(|_| std::io::Error::other("failed to initialize embedding client"))?,
            }),
            _ => None,
        };
        Ok(Self {
            llm: LlmClient::from_env()
                .map_err(|_| std::io::Error::other("failed to initialize LLM HTTP client"))?,
            mode: env::var("IRIS_BOT_ENRICH_LLM")
                .or_else(|_| env::var("QUICKBIT_ENRICH_LLM"))
                .unwrap_or_else(|_| "auto".to_owned()),
            cluster_similarity_threshold: cluster_similarity_threshold_from_env()?,
            embedding_service,
        })
    }

    pub(crate) fn cluster_similarity_threshold(&self) -> f64 {
        self.cluster_similarity_threshold
    }

    pub(crate) async fn process(&self, signal: Signal) -> Signal {
        let mut signal = process_with_llm(signal, &self.mode, &self.llm).await;
        if let Some(service) = &self.embedding_service {
            let text = iris_bot_engine::signal_semantic_text(&signal);
            if let Some(embedding) = service.embed(&text).await {
                signal.embedding = embedding;
            }
        }
        signal
    }
}

impl EmbeddingService {
    async fn embed(&self, text: &str) -> Option<Vec<f64>> {
        let response = self
            .client
            .post(&self.url)
            .bearer_auth(&self.token)
            .json(&EmbeddingRequest { text })
            .send()
            .await;
        let response = match response {
            Ok(response) if response.status().is_success() => response,
            Ok(response) => {
                tracing::warn!(status = %response.status(), "embedding service rejected request; keeping Rust fallback");
                return None;
            }
            Err(error) => {
                tracing::warn!(%error, "embedding service unavailable; keeping Rust fallback");
                return None;
            }
        };
        let embedding = match response.json::<EmbeddingResponse>().await {
            Ok(response) => response.embedding,
            Err(error) => {
                tracing::warn!(%error, "invalid embedding service response; keeping Rust fallback");
                return None;
            }
        };
        let norm = embedding
            .iter()
            .map(|value| value * value)
            .sum::<f64>()
            .sqrt();
        if embedding.len() != 384
            || embedding.iter().any(|value| !value.is_finite())
            || !norm.is_finite()
            || norm == 0.0
        {
            tracing::warn!("embedding service returned an invalid vector; keeping Rust fallback");
            return None;
        }
        Some(embedding)
    }
}

fn cluster_similarity_threshold_from_env() -> std::io::Result<f64> {
    let raw = env::var("ENGINE_CLUSTER_SIMILARITY_THRESHOLD").unwrap_or_else(|_| "0.72".to_owned());
    let threshold = raw.parse::<f64>().map_err(|_| {
        std::io::Error::other("ENGINE_CLUSTER_SIMILARITY_THRESHOLD must be a number from 0 to 1")
    })?;
    if !threshold.is_finite() || !(0.0..=1.0).contains(&threshold) {
        return Err(std::io::Error::other(
            "ENGINE_CLUSTER_SIMILARITY_THRESHOLD must be between 0 and 1",
        ));
    }
    Ok(threshold)
}

#[post("/internal/engine/process")]
async fn process(
    request: HttpRequest,
    config: web::Data<AppConfig>,
    pool: web::Data<PgPool>,
    runtime: web::Data<EngineRuntime>,
    payload: web::Json<Value>,
) -> HttpResponse {
    let Some(expected) = config.engine_internal_token.as_deref() else {
        return HttpResponse::NotFound().json(json!({"detail": "Not found"}));
    };
    let supplied = request
        .headers()
        .get("x-engine-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if !constant_time_eq(supplied.as_bytes(), expected.as_bytes()) {
        return HttpResponse::Unauthorized().json(json!({"detail": "Unauthorized"}));
    }

    if let Some(engine_project_id) = request
        .headers()
        .get("x-engine-project-id")
        .and_then(|value| value.to_str().ok())
    {
        let Ok(engine_project_id) = Uuid::from_str(engine_project_id) else {
            return HttpResponse::UnprocessableEntity()
                .json(json!({"detail": "Invalid engine project ID"}));
        };
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM engine_projects WHERE id = $1)",
        )
        .bind(engine_project_id)
        .fetch_one(pool.get_ref())
        .await;
        if !matches!(exists, Ok(true)) {
            return HttpResponse::NotFound().json(json!({"detail": "Engine project not found"}));
        }
    }

    let mut signal: Signal = match serde_json::from_value(payload.into_inner()) {
        Ok(signal) => signal,
        Err(_) => {
            return HttpResponse::UnprocessableEntity().json(json!({"detail": "Invalid signal"}))
        }
    };
    if signal.content.trim().is_empty() {
        return HttpResponse::UnprocessableEntity().json(json!({"detail": "Content is required"}));
    }

    signal = process_with_llm(signal, &runtime.mode, &runtime.llm).await;

    let output = json!({
        "content": signal.content,
        "valid": signal.valid,
        "validation_errors": signal.validation_errors,
        "language": signal.language,
        "sentiment": signal.sentiment,
        "summary": signal.summary,
        "category": signal.category,
        "intent": signal.intent,
        "enrichment": signal.enrichment,
        "embedding": signal.embedding,
        "normalized_content": signal.normalized_content,
        "signal_type": signal.signal_type,
        "failure_mode": signal.failure_mode,
        "severity": signal.severity,
        "quality_score": signal.quality_score,
        "semantic_confidence": signal.semantic_confidence,
        "keywords": signal.keywords,
        "entities": signal.entities,
        "technical": signal.technical,
        "user_impact": signal.user_impact,
        "business_impact": signal.business_impact,
        "enrichment_source": signal.enrichment_source,
        "enrichment_version": signal.enrichment_version,
        "metadata": signal.metadata,
    });
    HttpResponse::Ok().json(output)
}

pub fn configure(config: &mut web::ServiceConfig) {
    config.service(process);
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    let mut difference = left.len() ^ right.len();
    for index in 0..left.len().max(right.len()) {
        difference |= usize::from(*left.get(index).unwrap_or(&0) ^ *right.get(index).unwrap_or(&0));
    }
    difference == 0
}
