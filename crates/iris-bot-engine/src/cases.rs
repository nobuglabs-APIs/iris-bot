use crate::Signal;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// Deterministic case-level aggregation over a cluster's processed signals.
///
/// `id` is supplied by the persistence/API layer so this crate does not own a
/// database or identifier policy. The scoring fields mirror the legacy Python
/// `CaseStage`; `trend_score` is carried forward from a previous summary.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaseSummary {
    pub id: String,
    pub title: String,
    pub category: Option<String>,
    pub intent: Option<String>,
    pub total_signals: usize,
    pub negative_signals: usize,
    pub positive_signals: usize,
    pub neutral_signals: usize,
    pub impact_score: f64,
    pub severity_score: f64,
    pub recurrence_score: f64,
    pub trend_score: f64,
    pub evidence_strength: f64,
    pub quality_score: f64,
    pub signal_types: Vec<String>,
    pub failure_modes: Vec<String>,
    pub layers: Vec<String>,
    pub multi_layer: bool,
    pub pattern: String,
    pub correlation: Option<Value>,
    pub agreements: Option<Value>,
    pub relationships: Vec<Value>,
    pub hypotheses: Vec<Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct CountedValue {
    value: String,
    count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct FailureModeConfidence {
    mode: String,
    confidence: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct CaseReference {
    content: String,
    metadata: serde_json::Value,
    technical: serde_json::Value,
}

/// Detect the deterministic relationship between two processed signals and
/// return the record plus its semantic-agreement sample, when embeddings exist.
pub fn relate_signals(
    first_id: &str,
    first: &Signal,
    first_created_at_ms: i64,
    second_id: &str,
    second: &Signal,
    second_created_at_ms: i64,
) -> (Value, Option<f64>) {
    let (left_id, left, left_time, right_id, right, right_time) =
        if (first_created_at_ms, first_id) <= (second_created_at_ms, second_id) {
            (
                first_id,
                first,
                first_created_at_ms,
                second_id,
                second,
                second_created_at_ms,
            )
        } else {
            (
                second_id,
                second,
                second_created_at_ms,
                first_id,
                first,
                first_created_at_ms,
            )
        };
    let mut reasons = Vec::new();
    let mut score = 0.0;
    let same_category = left.category.as_deref().is_some_and(|category| {
        !category.is_empty() && right.category.as_deref() == Some(category)
    });
    if same_category {
        score += 0.25;
        reasons.push("same domain");
    }

    let left_operation = left.technical.get("operation").and_then(Value::as_str);
    let right_operation = right.technical.get("operation").and_then(Value::as_str);
    let left_mode = left.failure_mode.as_deref().filter(|mode| !mode.is_empty());
    let right_mode = right
        .failure_mode
        .as_deref()
        .filter(|mode| !mode.is_empty());
    let left_layer = left_mode.and_then(layer_for_failure_mode);
    let right_layer = right_mode.and_then(layer_for_failure_mode);
    if left_operation.is_some() && left_operation == right_operation {
        score += 0.25;
        reasons.push("same workflow");
    } else if left_mode.is_some() && right_mode.is_some() && same_category {
        score += 0.15;
        reasons.push("same workflow context");
        if left_layer.is_some() && right_layer.is_some() && left_layer != right_layer {
            score += 0.10;
            reasons.push("compatible operations");
        }
    }

    let semantic_sample = (!left.embedding.is_empty() && !right.embedding.is_empty())
        .then(|| cosine_similarity(&left.embedding, &right.embedding).max(0.0));
    let semantic = semantic_sample.unwrap_or(0.0);
    if semantic > 0.0 {
        score += 0.35 * semantic;
        if semantic >= 0.75 {
            reasons.push("similar wording");
        } else if semantic >= 0.55 {
            reasons.push("related wording");
        }
    }

    let span_minutes = (right_time.saturating_sub(left_time).max(0) as f64) / 60_000.0;
    let temporal = (-span_minutes / 30.0).exp();
    score += 0.15 * temporal;
    if temporal >= 0.5 {
        reasons.push("close in time");
    } else {
        reasons.push("recurring pattern");
    }
    let confidence = round2(score.min(1.0));
    let mut relationship = if confidence >= 0.68 {
        "likely_same_incident"
    } else if confidence >= 0.55 {
        "possibly_related"
    } else if confidence >= 0.40 {
        "co_occurrence"
    } else {
        "independent"
    };
    if temporal < 0.5 && relationship == "likely_same_incident" {
        relationship = "possibly_related";
    }
    let layers = [left_layer, right_layer]
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let record = json!({
        "signal_ids": [left_id, right_id],
        "relationship": relationship,
        "confidence": confidence,
        "semantic": round2(semantic),
        "temporal": round2(temporal),
        "span_minutes": round1(span_minutes),
        "layers": layers,
        "reasons": reasons,
    });
    (record, semantic_sample)
}

fn cosine_similarity(left: &[f64], right: &[f64]) -> f64 {
    if left.is_empty() || right.is_empty() || left.len() != right.len() {
        return 0.0;
    }
    let dot = left.iter().zip(right).map(|(a, b)| a * b).sum::<f64>();
    let left_norm = left.iter().map(|value| value * value).sum::<f64>().sqrt();
    let right_norm = right.iter().map(|value| value * value).sum::<f64>().sqrt();
    if left_norm == 0.0 || right_norm == 0.0 {
        return 0.0;
    }
    (dot / (left_norm * right_norm)).clamp(-1.0, 1.0)
}

/// Serializable incremental state for a case. Persist it next to the summary
/// so adding one signal does not require loading and deserializing the full
/// cluster history.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaseAggregate {
    id: String,
    total_signals: usize,
    negative_signals: usize,
    positive_signals: usize,
    neutral_signals: usize,
    sentiment_counts: Vec<CountedValue>,
    category_counts: Vec<CountedValue>,
    intent_counts: Vec<CountedValue>,
    technical_category_counts: Vec<CountedValue>,
    operation_counts: Vec<CountedValue>,
    failure_mode_confidences: Vec<FailureModeConfidence>,
    technical_signal_count: usize,
    first_seen_ms: Option<i64>,
    last_seen_ms: Option<i64>,
    relationship_pair_count: usize,
    relationships: Vec<Value>,
    semantic_pair_sum: f64,
    semantic_pair_count: usize,
    cross_layer_relationship_confidence: f64,
    quality_sum: f64,
    severity_sum: f64,
    evidence_sum: f64,
    signal_types: BTreeSet<String>,
    failure_modes: BTreeSet<String>,
    reference: Option<CaseReference>,
}

impl CaseAggregate {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Self::default()
        }
    }

    /// Fill an absent ID when recovering older aggregate JSON that used the
    /// migration's empty-object default.
    pub fn set_id_if_empty(&mut self, id: impl Into<String>) {
        if self.id.is_empty() {
            self.id = id.into();
        }
    }

    pub fn signal_count(&self) -> usize {
        self.total_signals
    }

    /// Record one newly associated signal. The caller is responsible for
    /// calling this only once for each signal/cluster association.
    pub fn record_signal(&mut self, signal: &Signal) {
        self.record_signal_at(signal, 0);
    }

    /// Record a signal with its persisted ingestion timestamp (Unix millis).
    pub fn record_signal_at(&mut self, signal: &Signal, created_at_ms: i64) {
        self.total_signals = self.total_signals.saturating_add(1);
        if created_at_ms > 0 {
            self.first_seen_ms = Some(
                self.first_seen_ms
                    .map_or(created_at_ms, |first| first.min(created_at_ms)),
            );
            self.last_seen_ms = Some(
                self.last_seen_ms
                    .map_or(created_at_ms, |last| last.max(created_at_ms)),
            );
        }
        match signal.sentiment.as_str() {
            "negative" => self.negative_signals = self.negative_signals.saturating_add(1),
            "positive" => self.positive_signals = self.positive_signals.saturating_add(1),
            _ => self.neutral_signals = self.neutral_signals.saturating_add(1),
        }
        if !signal.sentiment.is_empty() && signal.sentiment != "neutral" {
            increment_count(&mut self.sentiment_counts, &signal.sentiment);
        }

        if let Some(category) = signal.category.as_deref().filter(|value| !value.is_empty()) {
            increment_count(&mut self.category_counts, category);
        }
        if let Some(intent) = signal.intent.as_deref().filter(|value| !value.is_empty()) {
            increment_count(&mut self.intent_counts, intent);
        }

        let quality = nonzero_or(signal.quality_score, 0.5);
        let semantic_confidence = nonzero_or(signal.semantic_confidence, 0.5);
        self.quality_sum += quality;
        self.evidence_sum += semantic_confidence * quality;
        self.severity_sum += match signal.severity.as_str() {
            "medium" => 0.5,
            "high" => 0.8,
            "critical" => 1.0,
            _ => 0.25,
        };

        self.signal_types.insert(signal.signal_type.clone());
        if let Some(failure_mode) = signal
            .failure_mode
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            self.failure_modes.insert(failure_mode.to_owned());
            let confidence = nonzero_or(signal.semantic_confidence, 0.5);
            if let Some(entry) = self
                .failure_mode_confidences
                .iter_mut()
                .find(|entry| entry.mode == failure_mode)
            {
                entry.confidence = entry.confidence.max(confidence);
            } else {
                self.failure_mode_confidences.push(FailureModeConfidence {
                    mode: failure_mode.to_owned(),
                    confidence,
                });
            }
        }
        let has_technical = signal
            .failure_mode
            .as_deref()
            .is_some_and(|mode| !mode.is_empty())
            || signal
                .technical
                .as_object()
                .is_some_and(|technical| !technical.is_empty());
        if has_technical {
            self.technical_signal_count = self.technical_signal_count.saturating_add(1);
            if let Some(category) = signal.category.as_deref().filter(|value| !value.is_empty()) {
                increment_count(&mut self.technical_category_counts, category);
            }
        }
        if let Some(operation) = signal
            .technical
            .get("operation")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
        {
            increment_count(&mut self.operation_counts, operation);
        }
        if self.reference.is_none() {
            self.reference = Some(CaseReference {
                content: signal.content.clone(),
                metadata: signal.metadata.clone(),
                technical: signal.technical.clone(),
            });
        }
    }

    /// Backfill approximate case time bounds from the persisted case row when
    /// reading an aggregate created before timestamp tracking was introduced.
    pub fn set_time_bounds_if_missing(&mut self, first_seen_ms: i64, last_seen_ms: i64) {
        if self.first_seen_ms.is_none() && first_seen_ms > 0 {
            self.first_seen_ms = Some(first_seen_ms);
        }
        if self.last_seen_ms.is_none() && last_seen_ms > 0 {
            self.last_seen_ms = Some(last_seen_ms);
        }
    }

    /// Add one exact pairwise signal relationship while keeping only the
    /// strongest 50 examples in the serialized aggregate.
    pub fn record_relationship(&mut self, relationship: Value, semantic: Option<f64>) {
        self.relationship_pair_count = self.relationship_pair_count.saturating_add(1);
        if let Some(semantic) = semantic {
            self.semantic_pair_sum += semantic;
            self.semantic_pair_count = self.semantic_pair_count.saturating_add(1);
        }
        let layers = relationship
            .get("layers")
            .and_then(Value::as_array)
            .map(|layers| {
                layers
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<BTreeSet<_>>()
            })
            .unwrap_or_default();
        if layers.len() >= 2 {
            self.cross_layer_relationship_confidence =
                self.cross_layer_relationship_confidence.max(
                    relationship
                        .get("confidence")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                );
        }
        self.relationships.push(relationship);
        self.relationships.sort_by(|left, right| {
            right
                .get("confidence")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .total_cmp(
                    &left
                        .get("confidence")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                )
                .then_with(|| {
                    left.get("signal_ids")
                        .and_then(Value::as_array)
                        .map(|ids| {
                            ids.iter()
                                .map(Value::to_string)
                                .collect::<Vec<_>>()
                                .join(",")
                        })
                        .cmp(
                            &right
                                .get("signal_ids")
                                .and_then(Value::as_array)
                                .map(|ids| {
                                    ids.iter()
                                        .map(Value::to_string)
                                        .collect::<Vec<_>>()
                                        .join(",")
                                }),
                        )
                })
        });
        self.relationships.truncate(50);
    }

    pub fn summarize(&self, previous: Option<&CaseSummary>) -> Option<CaseSummary> {
        let total = self.total_signals;
        if total == 0 {
            return None;
        }

        let category = most_common(&self.category_counts);
        let intent = most_common(&self.intent_counts);
        let quality = self.quality_sum / total as f64;
        let severity = self.severity_sum / total as f64;
        let evidence = self.evidence_sum / total as f64;
        let signal_types = self.signal_types.iter().cloned().collect::<Vec<_>>();
        let failure_modes = self.failure_modes.iter().cloned().collect::<Vec<_>>();
        let (layers, multi_layer, pattern) = classify_case_layers(&failure_modes, &signal_types);
        let base_title = build_title(
            category.as_deref(),
            intent.as_deref(),
            &failure_modes,
            &signal_types,
            self.reference.as_ref(),
        );
        let title = if multi_layer {
            category.as_deref().map_or_else(
                || "Multi-layer flow failure".to_owned(),
                |category| format!("{} flow failure", capitalize(category)),
            )
        } else {
            base_title
        };
        let relationships_complete =
            self.relationship_pair_count == total.saturating_mul(total.saturating_sub(1)) / 2;
        let correlation =
            self.correlation(total, multi_layer, &failure_modes, relationships_complete);
        let agreements = self.agreements(total, quality, &correlation);
        let case_evidence = if agreements.get("informative").and_then(Value::as_bool) == Some(true)
        {
            agreements
                .get("evidence_strength")
                .and_then(Value::as_f64)
                .unwrap_or(evidence)
        } else {
            evidence
        };
        let hypotheses = self.hypotheses(&failure_modes, multi_layer);

        Some(CaseSummary {
            id: previous.map_or_else(|| self.id.clone(), |case| case.id.clone()),
            title,
            category,
            intent,
            total_signals: total,
            negative_signals: self.negative_signals,
            positive_signals: self.positive_signals,
            neutral_signals: self.neutral_signals,
            impact_score: round2(
                (0.30 + 0.20 * severity + 0.10 * total.saturating_sub(1) as f64).min(1.0),
            ),
            severity_score: round2(severity),
            recurrence_score: round2((0.35 + 0.22 * total.saturating_sub(1) as f64).min(1.0)),
            trend_score: previous.map_or(0.0, |case| case.trend_score),
            evidence_strength: round2(case_evidence),
            quality_score: round2(quality),
            signal_types,
            failure_modes,
            layers,
            multi_layer,
            pattern: pattern.to_owned(),
            correlation,
            agreements: Some(agreements),
            relationships: self.relationships.clone(),
            hypotheses,
        })
    }

    fn correlation(
        &self,
        total: usize,
        multi_layer: bool,
        failure_modes: &[String],
        relationships_complete: bool,
    ) -> Option<Value> {
        if total < 2 {
            return None;
        }
        let mut cooccurrence = 0.5 + 0.15 * total.saturating_sub(1) as f64;
        let mut basis = vec![format!("{total} signals consolidated into one case")];
        if multi_layer {
            cooccurrence += 0.15;
            basis.push("failures span frontend and backend layers".to_owned());
        }
        if failure_modes.len() >= 2 {
            cooccurrence += 0.10;
            basis.push(format!(
                "multiple failure modes ({})",
                failure_modes.join(", ")
            ));
        }
        cooccurrence = cooccurrence.min(1.0);
        let span_minutes = match (self.first_seen_ms, self.last_seen_ms) {
            (Some(first), Some(last)) => (last.saturating_sub(first).max(0) as f64) / 60_000.0,
            _ => 0.0,
        };
        let temporal = (-span_minutes / 30.0).exp();
        if span_minutes < 1.0 {
            basis.push("signals arrived within the same minute".to_owned());
        } else if span_minutes < 10.0 {
            basis.push(format!("signals arrived within {span_minutes:.0} minutes"));
        } else {
            basis.push(format!("signals span {span_minutes:.0} minutes (recurrent occurrences, not a single burst)"));
        }
        let shared_operation = self
            .operation_counts
            .iter()
            .max_by_key(|entry| entry.count)
            .filter(|entry| entry.count >= 2);
        let operational = if let Some(operation) = shared_operation {
            basis.push(format!("shared operation ({})", operation.value));
            1.0
        } else if self.technical_signal_count >= 2 && self.technical_category_counts.len() == 1 {
            basis.push(format!(
                "same {} workflow across signals",
                self.technical_category_counts[0].value
            ));
            0.5
        } else {
            0.0
        };
        let strength = round2((0.5 * cooccurrence + 0.3 * temporal + 0.2 * operational).min(1.0));
        Some(json!({
            "strength": strength,
            "confidence": round2((strength * 0.9).min(1.0)),
            "temporal": round2(temporal),
            "operational": round2(operational),
            "span_minutes": round1(span_minutes),
            "basis": basis,
            "method": "temporal+co-occurrence+operational",
            "relationship_count": self.relationship_pair_count,
            "relationships_complete": relationships_complete,
            "relationships_truncated": self.relationship_pair_count > self.relationships.len()
        }))
    }

    fn agreements(&self, total: usize, quality: f64, correlation: &Option<Value>) -> Value {
        if total < 2 {
            return json!({"informative":false,"agreement_score":0.0,"evidence_strength":0.0,"basis":["single signal: agreement not computable"]});
        }
        let category = majority_agreement(&self.category_counts);
        let intent = majority_agreement(&self.intent_counts);
        let semantic = (self.semantic_pair_count > 0
            && self.relationship_pair_count == total.saturating_mul(total.saturating_sub(1)) / 2)
            .then(|| self.semantic_pair_sum / self.semantic_pair_count as f64);
        let informative_sentiment_total = self
            .sentiment_counts
            .iter()
            .map(|entry| entry.count)
            .sum::<usize>();
        let sentiment = (informative_sentiment_total >= 2).then(|| {
            self.sentiment_counts
                .iter()
                .map(|entry| entry.count)
                .max()
                .unwrap_or_default() as f64
                / informative_sentiment_total as f64
        });
        let terms = [semantic, category, intent, sentiment]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        let agreement = if terms.is_empty() {
            0.0
        } else {
            terms.iter().sum::<f64>() / terms.len() as f64
        };
        let coherence = correlation
            .as_ref()
            .and_then(|value| value.get("confidence"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let evidence = round2(
            (0.30 * agreement
                + 0.25 * (total as f64 / 5.0).min(1.0)
                + 0.20 * quality
                + 0.25 * coherence)
                .min(1.0),
        );
        let mut basis = Vec::new();
        if let Some(value) = semantic {
            basis.push(format!("semantic agreement {value:.2}"));
        }
        if let Some(value) = category {
            basis.push(format!("category agreement {value:.2}"));
        }
        if let Some(value) = intent {
            basis.push(format!("intent agreement {value:.2}"));
        }
        if let Some(value) = sentiment {
            basis.push(format!("sentiment agreement {value:.2}"));
        }
        json!({"informative":true,"semantic_agreement":semantic,"category_agreement":category,"intent_agreement":intent,"sentiment_agreement":sentiment,"sentiment_informative":sentiment.is_some(),"agreement_score":round2(agreement),"evidence_strength":evidence,"basis":basis})
    }

    fn hypotheses(&self, failure_modes: &[String], multi_layer: bool) -> Vec<Value> {
        let category = self
            .category_counts
            .iter()
            .max_by_key(|entry| entry.count)
            .map_or("product", |entry| entry.value.as_str());
        let mut hypotheses = failure_modes.iter().filter_map(|mode| {
            let layer = layer_for_failure_mode(mode)?;
            let confidence = self.failure_mode_confidences.iter().find(|entry| entry.mode == *mode).map_or(0.5, |entry| entry.confidence);
            let label = mode.split('_').map(capitalize).collect::<Vec<_>>().join(" ");
            Some(json!({"id":format!("H_{layer}_{mode}"),"layer":layer,"failure_mode":mode,"title":format!("{} {category} failure ({label})",capitalize(layer)),"confidence":round2(confidence)}))
        }).collect::<Vec<_>>();
        if multi_layer && hypotheses.len() >= 2 {
            let top = hypotheses
                .iter()
                .filter_map(|hypothesis| hypothesis.get("confidence").and_then(Value::as_f64))
                .fold(0.0, f64::max);
            let relationship = self.cross_layer_relationship_confidence;
            let confidence = if relationship > 0.0 {
                0.5 * top + 0.4 * relationship
            } else {
                0.55 * top
            };
            hypotheses.push(json!({"id":"H_shared","layer":"shared","failure_mode":Value::Null,"title":format!("Shared {category} workflow issue spanning layers"),"confidence":round2(confidence.min(1.0))}));
        }
        hypotheses.sort_by(|a, b| {
            b.get("confidence")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .total_cmp(&a.get("confidence").and_then(Value::as_f64).unwrap_or(0.0))
        });
        hypotheses
    }
}

/// Aggregate a non-empty set of signals into the deterministic fields of a
/// case. The caller supplies the case ID and may pass a previous summary to
/// keep its ID and trend score stable across updates.
pub fn summarize_case(
    id: impl Into<String>,
    signals: &[Signal],
    previous: Option<&CaseSummary>,
) -> Option<CaseSummary> {
    let mut aggregate = CaseAggregate::new(id);
    for signal in signals {
        aggregate.record_signal(signal);
    }
    aggregate.summarize(previous)
}

fn nonzero_or(value: f64, fallback: f64) -> f64 {
    if value == 0.0 {
        fallback
    } else {
        value
    }
}

// Match collections.Counter.most_common(1): ties are resolved by first
// appearance in the input sequence.
fn increment_count(values: &mut Vec<CountedValue>, value: &str) {
    if let Some(entry) = values.iter_mut().find(|entry| entry.value == value) {
        entry.count = entry.count.saturating_add(1);
    } else {
        values.push(CountedValue {
            value: value.to_owned(),
            count: 1,
        });
    }
}

fn most_common(values: &[CountedValue]) -> Option<String> {
    let mut best: Option<&CountedValue> = None;
    for value in values {
        if best.map_or(true, |current| value.count > current.count) {
            best = Some(value);
        }
    }
    best.map(|value| value.value.clone())
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn majority_agreement(values: &[CountedValue]) -> Option<f64> {
    let total = values.iter().map(|entry| entry.count).sum::<usize>();
    (total > 0).then(|| {
        values
            .iter()
            .map(|entry| entry.count)
            .max()
            .unwrap_or_default() as f64
            / total as f64
    })
}

fn layer_for_failure_mode(mode: &str) -> Option<&'static str> {
    match mode {
        "javascript_runtime_error" => Some("frontend"),
        "http_5xx" | "http_4xx" | "database_error" | "network_error" | "timeout" => Some("backend"),
        "performance_degradation" => Some("infrastructure"),
        _ => None,
    }
}

/// Derive product layers and failure pattern from the legacy signal labels.
pub fn classify_case_layers(
    failure_modes: &[String],
    signal_types: &[String],
) -> (Vec<String>, bool, &'static str) {
    let technical_layers = failure_modes
        .iter()
        .filter_map(|mode| layer_for_failure_mode(mode))
        .collect::<BTreeSet<_>>();
    let multi_layer = technical_layers.len() >= 2;
    let pattern = if multi_layer {
        "cross_layer_failure"
    } else if !technical_layers.is_empty() {
        "single_layer_failure"
    } else {
        "feedback_only"
    };
    let mut layers = technical_layers
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if signal_types.iter().any(|signal_type| {
        matches!(
            signal_type.as_str(),
            "user_feedback" | "complaint" | "praise" | "request"
        )
    }) {
        layers.push("feedback".to_owned());
    }
    (layers, multi_layer, pattern)
}

fn build_title(
    category: Option<&str>,
    intent: Option<&str>,
    failure_modes: &[String],
    signal_types: &[String],
    reference: Option<&CaseReference>,
) -> String {
    let category = category
        .map(str::trim)
        .filter(|value| !value.is_empty() && !is_useless_category(value));
    let intent = intent.unwrap_or_default().trim().to_lowercase();

    if let Some(error_type) = reference
        .and_then(|reference| reference.technical.get("error_type"))
        .and_then(|value| value.as_str())
    {
        let error_type = error_type.trim();
        if !error_type.is_empty() {
            if let Some(component) = reference
                .and_then(|reference| reference.technical.get("component"))
                .and_then(|value| value.as_str())
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                return format!("{error_type} in {component}");
            }
            return error_type.to_owned();
        }
    }

    const FAILURE_TITLES: &[(&str, &str)] = &[
        ("javascript_runtime_error", "Browser runtime error"),
        ("undefined_reference", "Reference error"),
        ("http_5xx", "Server error"),
        ("http_4xx", "Request error"),
        ("timeout", "Request timeout"),
        ("database_error", "Database error"),
        ("network_error", "Connectivity error"),
        ("performance_degradation", "Performance degradation"),
        ("usability_issue", "Usability issue"),
        ("functional_failure", "Functional failure"),
    ];
    for (mode, label) in FAILURE_TITLES {
        if failure_modes.iter().any(|value| value.as_str() == *mode) {
            return category.map_or_else(
                || (*label).to_owned(),
                |category| format!("{label} on {}", capitalize(category)),
            );
        }
    }

    if let Some(category) = category {
        let suffix = match intent.as_str() {
            "bug" => "issue",
            "performance" => "performance issue",
            "request" | "feature_request" => "improvement request",
            "usability" => "usability issue",
            "praise" => "positive signal",
            _ => return capitalize(category),
        };
        return format!("{} {suffix}", capitalize(category));
    }

    let intent_title = match intent.as_str() {
        "bug" => Some("Reported bug"),
        "performance" => Some("Performance issue"),
        "request" | "feature_request" => Some("Feature request"),
        "usability" => Some("Usability issue"),
        "praise" => Some("Positive feedback"),
        _ => None,
    };
    if let Some(title) = intent_title {
        return title.to_owned();
    }

    if let Some(event_type) = reference
        .and_then(|reference| reference.metadata.get("event_type"))
        .and_then(|value| value.as_str())
    {
        let normalized = event_type.to_lowercase();
        let title = match normalized.as_str() {
            "idle" => "Inactive session".to_owned(),
            "error" => {
                if let Some(message) = reference
                    .and_then(|reference| reference.content.split_once("Page error:"))
                    .map(|(_, message)| message.trim())
                    .filter(|message| !message.is_empty())
                {
                    snippet(message, 60)
                } else {
                    "Page error".to_owned()
                }
            }
            "rage_click" => "Frustrated clicks".to_owned(),
            "unresponsive_click" => "Unresponsive page".to_owned(),
            "mouse_shake" => "Frustration detected".to_owned(),
            "page_view" => "Page navigation".to_owned(),
            "text_feedback" => {
                if let Some(content) = reference
                    .map(|reference| reference.content.trim())
                    .filter(|content| *content != "Text feedback provided" && !content.is_empty())
                {
                    snippet(content, 64)
                } else {
                    "User feedback".to_owned()
                }
            }
            "fetch_error" | "network_error" => "Network failure".to_owned(),
            value => capitalize_lower_rest(&value.replace('_', " ")),
        };
        return title;
    }

    if let Some(content) = reference
        .map(|reference| reference.content.trim())
        .filter(|content| content.chars().count() > 3)
    {
        return snippet(content, 64);
    }

    const SIGNAL_TYPE_TITLES: &[(&str, &str)] = &[
        ("technical_error", "Technical error"),
        ("system_event", "System event"),
        ("performance_event", "Performance issue"),
        ("complaint", "Reported complaint"),
        ("user_feedback", "User feedback"),
        ("praise", "Positive feedback"),
        ("request", "Feature request"),
    ];
    for signal_type in signal_types {
        if let Some((_, title)) = SIGNAL_TYPE_TITLES
            .iter()
            .find(|(key, _)| signal_type.eq_ignore_ascii_case(key))
        {
            return (*title).to_owned();
        }
    }
    "Untagged".to_owned()
}

fn is_useless_category(value: &str) -> bool {
    matches!(
        value.to_lowercase().as_str(),
        "other"
            | "unknown"
            | "unspecified"
            | "misc"
            | "miscellaneous"
            | "n/a"
            | "na"
            | "none"
            | "explore"
            | "general"
            | "undefined"
    )
}

fn capitalize(value: &str) -> String {
    let mut characters = value.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

fn capitalize_lower_rest(value: &str) -> String {
    let mut characters = value.chars();
    match characters.next() {
        Some(first) => first
            .to_uppercase()
            .chain(characters.flat_map(char::to_lowercase))
            .collect(),
        None => String::new(),
    }
}

fn snippet(value: &str, limit: usize) -> String {
    let compact = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut words = compact.splitn(2, char::is_whitespace);
    let first = words.next().unwrap_or_default();
    let without_article = if ["a", "an", "the", "my", "i", "we", "please"]
        .iter()
        .any(|article| first.eq_ignore_ascii_case(article))
    {
        words.next().unwrap_or_default().to_owned()
    } else {
        compact
    };
    let capitalized = capitalize(&without_article);
    let characters = capitalized.chars().collect::<Vec<_>>();
    if characters.len() <= limit {
        capitalized
    } else {
        format!(
            "{}…",
            characters[..limit].iter().collect::<String>().trim_end()
        )
    }
}
