//! The Rust core of QuickBit Live's signal processing engine.
//!
//! This crate currently ports the deterministic normalization and validation
//! stages. Enrichment, embeddings, and the downstream intelligence pipeline
//! are being migrated in later phases.

/// Version of the Rust engine contract.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// A signal at the boundary of the deterministic processing pipeline.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Signal {
    pub content: String,
    pub valid: bool,
    pub validation_errors: Vec<String>,
}

impl Signal {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            valid: true,
            validation_errors: Vec::new(),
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
    signal
}

fn is_punctuation(character: char) -> bool {
    matches!(character, '!' | '?' | '.' | ',')
}
