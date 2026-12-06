use crate::Signal;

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
