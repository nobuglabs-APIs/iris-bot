use crate::Signal;
use std::collections::HashSet;

/// Minimal persisted data needed to compare a signal with an existing cluster.
#[derive(Clone, Debug, PartialEq)]
pub struct ClusterCandidate {
    pub id: String,
    pub centroid: Vec<f64>,
    pub signal_count: usize,
}

/// The best qualifying cluster and its raw cosine similarity.
#[derive(Clone, Debug, PartialEq)]
pub struct ClusterMatch {
    pub cluster_id: String,
    pub similarity: f64,
}

/// Find the closest existing cluster by cosine similarity between the signal
/// embedding and each stored centroid.
///
/// Invalid signals, empty/mismatched vectors, zero-norm vectors, and clusters
/// below `threshold` are ignored. Ties keep the earliest candidate. This is a
/// deliberately small replacement for the legacy `semantic.related` path:
/// it compares only the embedding to a centroid and does not provide semantic
/// model, keyword, or member-signal scoring parity with that Python algorithm.
pub fn best_cluster(
    signal: &Signal,
    candidates: &[ClusterCandidate],
    threshold: f64,
) -> Option<ClusterMatch> {
    if !signal.valid || signal.embedding.is_empty() {
        return None;
    }

    let mut best: Option<ClusterMatch> = None;
    for candidate in candidates {
        if candidate.signal_count == 0 {
            continue;
        }
        let Some(similarity) = cosine_similarity(&signal.embedding, &candidate.centroid) else {
            continue;
        };
        if best
            .as_ref()
            .map_or(true, |current| similarity > current.similarity)
        {
            best = Some(ClusterMatch {
                cluster_id: candidate.id.clone(),
                similarity,
            });
        }
    }

    best.filter(|candidate| candidate.similarity >= threshold)
}

/// Match a signal against cluster members using the legacy semantic score:
/// category conflicts are excluded, and matching category, failure mode,
/// signal type, and intent add their Python-compatible deterministic bonuses.
/// When member data is unavailable, retain the centroid-based fallback.
pub fn best_cluster_with_members(
    signal: &Signal,
    candidates: &[ClusterCandidate],
    members: &std::collections::HashMap<String, Vec<Signal>>,
    threshold: f64,
) -> Option<ClusterMatch> {
    if !signal.valid {
        return None;
    }
    let mut best: Option<ClusterMatch> = None;
    for candidate in candidates {
        if candidate.signal_count == 0 {
            continue;
        }
        let similarity = match members.get(&candidate.id) {
            Some(signals) if !signals.is_empty() => signals
                .iter()
                .filter_map(|member| related_score(signal, member))
                .max_by(f64::total_cmp),
            _ => cosine_similarity(&signal.embedding, &candidate.centroid),
        };
        let Some(similarity) = similarity else {
            continue;
        };
        if best
            .as_ref()
            .map_or(true, |current| similarity > current.similarity)
        {
            best = Some(ClusterMatch {
                cluster_id: candidate.id.clone(),
                similarity,
            });
        }
    }
    best.filter(|candidate| candidate.similarity >= threshold)
}

fn related_score(signal: &Signal, candidate: &Signal) -> Option<f64> {
    if category_conflicts(signal.category.as_deref(), candidate.category.as_deref()) {
        return None;
    }
    let similarity = match cosine_similarity(&signal.embedding, &candidate.embedding) {
        Some(score) => score,
        None => token_similarity(&signal.content, &candidate.content),
    };
    let mut score = similarity;
    if same_nonempty(signal.category.as_deref(), candidate.category.as_deref()) {
        score += 0.12;
    }
    if same_nonempty(
        signal.failure_mode.as_deref(),
        candidate.failure_mode.as_deref(),
    ) {
        score += 0.10;
    }
    if !signal.signal_type.is_empty() && signal.signal_type == candidate.signal_type {
        score += 0.04;
    }
    if same_nonempty(signal.intent.as_deref(), candidate.intent.as_deref()) {
        score += 0.08;
    }
    Some(score.min(1.0))
}

fn category_conflicts(left: Option<&str>, right: Option<&str>) -> bool {
    matches!((left, right), (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() && !a.eq_ignore_ascii_case(b))
}

fn same_nonempty(left: Option<&str>, right: Option<&str>) -> bool {
    matches!((left, right), (Some(a), Some(b)) if !a.is_empty() && a.eq_ignore_ascii_case(b))
}

fn token_similarity(left: &str, right: &str) -> f64 {
    let left = semantic_tokens(left);
    let right = semantic_tokens(right);
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let common = left.intersection(&right).count() as f64;
    common / ((left.len() * right.len()) as f64).sqrt()
}

fn semantic_tokens(text: &str) -> HashSet<String> {
    const STOPWORDS: &[&str] = &[
        "the", "a", "an", "is", "are", "to", "after", "before", "of", "and", "or", "on", "in",
        "for", "users", "user", "cannot", "can", "not", "does", "do", "it", "my", "our", "this",
    ];
    let aliases = [
        ("log", "login"),
        ("logging", "login"),
        ("logged", "login"),
        ("resetting", "reset"),
        ("resets", "reset"),
        ("fails", "fail"),
        ("failed", "fail"),
        ("broken", "fail"),
        ("breaks", "fail"),
        ("broke", "fail"),
        ("failing", "fail"),
        ("falhando", "fail"),
        ("falha", "fail"),
        ("falhou", "fail"),
        ("quebrado", "fail"),
        ("quebrou", "fail"),
        ("erro", "fail"),
        ("ruim", "fail"),
        ("bad", "fail"),
        ("users", "user"),
        ("lento", "slow"),
        ("lenta", "slow"),
        ("demorado", "slow"),
        ("feio", "ui"),
        ("feia", "ui"),
        ("botao", "ui"),
        ("botão", "ui"),
        ("carrinho", "cart"),
        ("pedido", "order"),
        ("compra", "purchase"),
        ("pagamento", "payment"),
        ("fatura", "invoice"),
    ];
    let mut tokens = HashSet::new();
    let mut word = String::new();
    let mut insert_word = |word: &str| {
        if word.chars().count() <= 2 || STOPWORDS.contains(&word) {
            return;
        }
        let normalized = aliases
            .iter()
            .find_map(|(from, to)| (*from == word).then_some(*to))
            .unwrap_or(word);
        tokens.insert(normalized.to_owned());
    };
    for character in text.to_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            word.push(character);
        } else if !word.is_empty() {
            insert_word(&word);
            word.clear();
        }
    }
    if !word.is_empty() {
        insert_word(&word);
    }
    let phrases = text.to_lowercase().replace('-', " ");
    if phrases.contains("log in") || phrases.contains("login") {
        tokens.insert("login".to_owned());
    }
    if phrases.contains("password reset") || phrases.contains("reset password") {
        tokens.insert("password_reset".to_owned());
    }
    tokens
}

/// Incrementally incorporate a signal embedding into a stored mean centroid.
///
/// Returns `false` without modifying the candidate when either vector is
/// empty, dimensions differ, or any component is non-finite. A candidate with
/// no prior signals adopts the incoming vector as its first centroid.
pub fn update_centroid(candidate: &mut ClusterCandidate, signal: &Signal) -> bool {
    let incoming = &signal.embedding;
    if !signal.valid || incoming.is_empty() || incoming.iter().any(|value| !value.is_finite()) {
        return false;
    }

    if candidate.signal_count == 0 || candidate.centroid.is_empty() {
        candidate.centroid = incoming.clone();
        candidate.signal_count = 1;
        return true;
    }

    if candidate.centroid.len() != incoming.len()
        || candidate.centroid.iter().any(|value| !value.is_finite())
    {
        return false;
    }

    let old_count = candidate.signal_count as f64;
    let new_count = old_count + 1.0;
    for (center, value) in candidate.centroid.iter_mut().zip(incoming) {
        *center += (value - *center) / new_count;
    }
    candidate.signal_count = candidate.signal_count.saturating_add(1);
    true
}

/// Return cosine similarity when the two embeddings have matching non-zero
/// dimensions and valid non-zero norms.
pub fn cosine_similarity(left: &[f64], right: &[f64]) -> Option<f64> {
    if left.is_empty()
        || left.len() != right.len()
        || left.iter().chain(right).any(|value| !value.is_finite())
    {
        return None;
    }

    let dot = left.iter().zip(right).map(|(a, b)| a * b).sum::<f64>();
    let left_norm = left.iter().map(|value| value * value).sum::<f64>().sqrt();
    let right_norm = right.iter().map(|value| value * value).sum::<f64>().sqrt();
    let denominator = left_norm * right_norm;
    if denominator == 0.0 || !denominator.is_finite() {
        return None;
    }

    let similarity = dot / denominator;
    similarity.is_finite().then(|| similarity.clamp(-1.0, 1.0))
}
