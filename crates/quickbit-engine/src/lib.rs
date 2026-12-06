//! The Rust core of QuickBit Live's signal processing engine.
//!
//! Deterministic normalization, validation, and rule-based signal enrichment
//! are implemented here. Provider calls and downstream intelligence are being
//! migrated in later phases.

mod cases;
mod clustering;
mod decisions;
mod embeddings;
mod enrichment;
mod intelligence;
mod llm;

pub use cases::{classify_case_layers, relate_signals, summarize_case, CaseAggregate, CaseSummary};
pub use clustering::{
    best_cluster, best_cluster_with_members, cosine_similarity, update_centroid, ClusterCandidate,
    ClusterMatch,
};
pub use decisions::{
    derive_decision, derive_decision_with_evidence, infer_root_cause, rank_decisions,
    DecisionSummary,
};
pub use embeddings::{fallback_embedding, semantic_text};
pub use enrichment::{combine_enrichment, enrich_with_rules, normalize_category, Enrichment};
pub use intelligence::{enrich_with_llm, process_intelligence, IntelligenceResult};
pub use llm::{LlmClient, LlmConfig};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Version of the Rust engine contract.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A signal at the boundary of the deterministic processing pipeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Signal {
    pub content: String,
    pub source: String,
    pub valid: bool,
    pub validation_errors: Vec<String>,
    pub language: String,
    pub sentiment: String,
    pub summary: Option<String>,
    pub category: Option<String>,
    pub intent: Option<String>,
    pub enrichment: Option<Enrichment>,
    pub embedding: Vec<f64>,
    pub normalized_content: Option<String>,
    pub signal_type: String,
    pub failure_mode: Option<String>,
    pub severity: String,
    pub quality_score: f64,
    pub semantic_confidence: f64,
    pub keywords: Vec<String>,
    pub entities: Vec<String>,
    pub technical: Value,
    pub user_impact: Value,
    pub business_impact: Value,
    pub enrichment_source: String,
    pub enrichment_version: Option<String>,
    pub metadata: Value,
}

impl Default for Signal {
    fn default() -> Self {
        Self::new("")
    }
}

impl Signal {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            source: "api".to_owned(),
            valid: true,
            validation_errors: Vec::new(),
            language: "unknown".to_owned(),
            sentiment: "unknown".to_owned(),
            summary: None,
            category: None,
            intent: None,
            enrichment: None,
            embedding: Vec::new(),
            normalized_content: None,
            signal_type: "unknown".to_owned(),
            failure_mode: None,
            severity: "low".to_owned(),
            quality_score: 0.0,
            semantic_confidence: 0.0,
            keywords: Vec::new(),
            entities: Vec::new(),
            technical: json!({}),
            user_impact: json!({}),
            business_impact: json!({}),
            enrichment_source: "none".to_owned(),
            enrichment_version: None,
            metadata: json!({}),
        }
    }
}

/// Normalize content using the same deterministic rules as the Python engine.
pub fn normalize(content: &str) -> String {
    let lowercased = content.trim().to_lowercase();
    let mut compact_punctuation = String::with_capacity(lowercased.len());
    let mut chars = lowercased.chars().peekable();

    while let Some(character) = chars.next() {
        if is_punctuation(character) {
            let mut punctuation = vec![character];
            while chars.peek().is_some_and(|next| is_punctuation(*next)) {
                punctuation.push(chars.next().expect("peeked character exists"));
            }
            if punctuation.len() == 1 {
                compact_punctuation.push(character);
            }
        } else {
            compact_punctuation.push(character);
        }
    }

    compact_punctuation
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Validate a normalized signal and return the stable API error messages.
pub fn validate(content: &str) -> Vec<String> {
    let trimmed = content.trim();
    let length = trimmed.chars().count();
    let mut errors = Vec::new();

    if trimmed.is_empty() {
        errors.push("Content cannot be empty.".to_owned());
    }
    if length < 3 {
        errors.push("Content is too short.".to_owned());
    }
    if length > 5_000 {
        errors.push("Content is too long.".to_owned());
    }

    errors
}

/// Run the currently ported deterministic pipeline stages on a signal.
pub fn process(mut signal: Signal) -> Signal {
    signal.content = normalize(&signal.content);
    signal.validation_errors = validate(&signal.content);
    signal.valid = signal.validation_errors.is_empty();

    if signal.valid {
        let enrichment = enrich_with_rules(&signal.content);
        signal.language = language_contract_value(&enrichment.language);
        signal.sentiment = sentiment_contract_value(&enrichment.sentiment);
        signal.summary = enrichment.summary.clone();
        signal.category = enrichment.category.clone();
        signal.intent = enrichment.intent.clone();
        signal.enrichment = Some(enrichment);
    }

    let intelligence = process_intelligence(
        &signal.content,
        signal.category.as_deref(),
        signal.intent.as_deref(),
        Some(&signal.sentiment),
        false,
    );
    apply_intelligence(&mut signal, intelligence);

    signal
}

/// Build the text consumed by the temporary Python SentenceTransformer bridge.
pub fn signal_semantic_text(signal: &Signal) -> String {
    let keyword_text = signal.keywords.join(" ");
    [
        Some(signal.content.as_str()),
        signal.category.as_deref(),
        signal.intent.as_deref(),
        signal.failure_mode.as_deref(),
        Some(signal.signal_type.as_str()),
        Some(keyword_text.as_str()),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" | ")
}

/// Asynchronous pipeline entry point with the configured LLM interpretation.
pub async fn process_with_llm(mut signal: Signal, llm_mode: &str, client: &LlmClient) -> Signal {
    signal = process(signal);
    let mut intelligence = process_intelligence(
        &signal.content,
        signal.category.as_deref(),
        signal.intent.as_deref(),
        Some(&signal.sentiment),
        false,
    );
    enrich_with_llm(&mut intelligence, &signal.content, llm_mode, client).await;
    apply_intelligence(&mut signal, intelligence);
    signal
}

/// Run the current Rust signal pipeline and conditionally supplement its
/// deterministic Brain result with the configured external LLM provider.
fn apply_intelligence(signal: &mut Signal, intelligence: IntelligenceResult) {
    signal.normalized_content = Some(intelligence.normalized_content.clone());
    signal.signal_type = intelligence.signal_type.clone();
    signal.category = intelligence.category.clone();
    signal.intent = intelligence.intent.clone();
    signal.sentiment = intelligence.sentiment.clone();
    signal.severity = intelligence.severity.clone();
    signal.failure_mode = intelligence.failure_mode.clone();
    signal.technical = intelligence.technical.clone();
    signal.keywords = intelligence.keywords.clone();
    signal.entities = intelligence.entities.clone();
    signal.quality_score = intelligence.quality_score;
    signal.semantic_confidence = intelligence.semantic_confidence;
    signal.user_impact = intelligence.user_impact.clone();
    signal.business_impact = intelligence.business_impact.clone();
    signal.enrichment_source = intelligence.enrichment_source.clone();
    signal.enrichment_version = Some(intelligence.enrichment_version.clone());
    signal.metadata["quickbit_enrichment"] = json!({
        "version": intelligence.enrichment_version,
        "signal_type": intelligence.signal_type,
        "failure_mode": intelligence.failure_mode,
        "quality_score": intelligence.quality_score,
        "semantic_confidence": intelligence.semantic_confidence,
        "source": intelligence.enrichment_source,
    });
    let semantic_text = semantic_text(&signal.content, &intelligence);
    signal.embedding = fallback_embedding(&semantic_text, 384);
}

fn language_contract_value(language: &str) -> String {
    match language.split(['-', '_']).next().unwrap_or_default() {
        "en" | "pt" | "es" | "fr" => language
            .split(['-', '_'])
            .next()
            .unwrap_or("unknown")
            .to_owned(),
        _ => "unknown".to_owned(),
    }
}

fn sentiment_contract_value(sentiment: &str) -> String {
    match sentiment {
        "positive" | "negative" | "neutral" | "mixed" => sentiment.to_owned(),
        _ => "unknown".to_owned(),
    }
}

fn is_punctuation(character: char) -> bool {
    matches!(character, '!' | '?' | '.' | ',')
}
