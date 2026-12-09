use blake2::{digest::consts::U16, Blake2b, Digest};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::IntelligenceResult;

const STOPWORDS: &[&str] = &[
    "the", "a", "an", "is", "are", "was", "were", "to", "of", "and", "or", "in", "on", "for", "at",
    "by", "with", "after", "before", "this", "that", "it", "as", "from", "be", "been", "being",
    "not", "no", "very", "too", "o", "os", "um", "uma", "de", "da", "do", "em", "para", "e", "ou",
    "com", "que", "é", "não", "na", "no",
];

const SYNONYMS: &[(&str, &str)] = &[
    ("broken", "fail"),
    ("breaks", "fail"),
    ("break", "fail"),
    ("broke", "fail"),
    ("fails", "fail"),
    ("failed", "fail"),
    ("failing", "fail"),
    ("fail", "fail"),
    ("falhando", "fail"),
    ("falha", "fail"),
    ("falhou", "fail"),
    ("quebrado", "fail"),
    ("quebrou", "fail"),
    ("erro", "fail"),
    ("bad", "fail"),
    ("ruim", "fail"),
    ("crash", "fail"),
    ("crashed", "fail"),
    ("crashes", "fail"),
    ("bug", "fail"),
    ("error", "fail"),
    ("errors", "fail"),
    ("slow", "slow"),
    ("lento", "slow"),
    ("lenta", "slow"),
    ("demorado", "slow"),
    ("login", "login"),
    ("log", "login"),
    ("logging", "login"),
    ("logged", "login"),
    ("logar", "login"),
    ("entrar", "login"),
    ("signin", "login"),
    ("sign", "login"),
    ("auth", "auth"),
    ("authentication", "auth"),
    ("authenticate", "auth"),
    ("authorization", "auth"),
    ("authorize", "auth"),
    ("checkout", "checkout"),
    ("carrinho", "cart"),
    ("cart", "cart"),
    ("pedido", "order"),
    ("order", "order"),
    ("compra", "purchase"),
    ("purchase", "purchase"),
    ("pagamento", "payment"),
    ("payment", "payment"),
    ("pagar", "payment"),
    ("billing", "billing"),
    ("fatura", "invoice"),
    ("invoice", "invoice"),
    ("subscription", "subscription"),
    ("assinatura", "subscription"),
    ("feio", "ui"),
    ("feia", "ui"),
    ("ugly", "ui"),
    ("botao", "ui"),
    ("botão", "ui"),
    ("button", "ui"),
    ("layout", "ui"),
    ("design", "ui"),
];

/// Build the exact semantic text consumed by the intelligence embedding stage.
pub fn semantic_text(raw: &str, result: &IntelligenceResult) -> String {
    let keyword_text = result.keywords.join(" ");
    [
        Some(raw),
        result.category.as_deref(),
        result.intent.as_deref(),
        result.failure_mode.as_deref(),
        Some(result.signal_type.as_str()),
        Some(keyword_text.as_str()),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" | ")
}

/// Port of `LocalEmbeddingProvider._fallback`, using Python-compatible
/// BLAKE2b token hashing and L2 normalization.
pub fn fallback_embedding(text: &str, dimensions: usize) -> Vec<f64> {
    if dimensions == 0 {
        return Vec::new();
    }

    let mut vector = vec![0.0; dimensions];
    for token in canonical_tokens(text) {
        let digest = Blake2b::<U16>::digest(token.as_bytes());
        let index =
            u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) as usize % dimensions;
        let sign = if digest[4] % 2 == 1 { 1.0 } else { -1.0 };
        vector[index] += sign * (1.0 + f64::from(digest[5]) / 255.0);
    }

    let norm = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
    if norm > 0.0 {
        for value in &mut vector {
            *value /= norm;
        }
    }
    vector
}

fn canonical_tokens(text: &str) -> Vec<String> {
    static TOKEN: OnceLock<Regex> = OnceLock::new();
    static STOP: OnceLock<HashSet<&'static str>> = OnceLock::new();
    static ALIASES: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

    let token = TOKEN.get_or_init(|| {
        Regex::new(r"[a-zA-Z0-9áéíóúâêôãõçü]+").expect("static embedding tokenizer must compile")
    });
    let stop = STOP.get_or_init(|| STOPWORDS.iter().copied().collect());
    let aliases = ALIASES.get_or_init(|| SYNONYMS.iter().copied().collect());

    token
        .find_iter(&text.to_lowercase())
        .map(|value| value.as_str())
        .filter(|value| value.chars().count() > 2 && !stop.contains(value))
        .map(|value| aliases.get(value).copied().unwrap_or(value).to_owned())
        .collect()
}
