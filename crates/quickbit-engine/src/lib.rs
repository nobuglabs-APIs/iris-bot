//! The Rust core of QuickBit Live's signal processing engine.
//!
//! Deterministic normalization, validation, and rule-based signal enrichment
//! are implemented here. Provider calls and downstream intelligence are being
//! migrated in later phases.

mod enrichment;

pub use enrichment::{combine_enrichment, enrich_with_rules, normalize_category, Enrichment};

use serde::{Deserialize, Serialize};

/// Version of the Rust engine contract.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A signal at the boundary of the deterministic processing pipeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Signal {
    pub content: String,
    pub valid: bool,
    pub validation_errors: Vec<String>,
    pub language: String,
    pub sentiment: String,
    pub summary: Option<String>,
    pub category: Option<String>,
    pub intent: Option<String>,
    pub enrichment: Option<Enrichment>,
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
            valid: true,
            validation_errors: Vec::new(),
            language: "unknown".to_owned(),
            sentiment: "unknown".to_owned(),
            summary: None,
            category: None,
            intent: None,
            enrichment: None,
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

    signal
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
