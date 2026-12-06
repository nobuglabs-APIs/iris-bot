use crate::Signal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Deterministic case-level aggregation over a cluster's processed signals.
///
/// `id` is supplied by the persistence/API layer so this crate does not own a
/// database or identifier policy. The scoring fields mirror the legacy Python
/// `CaseStage`; `trend_score` is carried forward from a previous summary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct CountedValue {
    value: String,
    count: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct CaseReference {
    content: String,
    metadata: serde_json::Value,
    technical: serde_json::Value,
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
    category_counts: Vec<CountedValue>,
    intent_counts: Vec<CountedValue>,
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
        self.total_signals = self.total_signals.saturating_add(1);
        match signal.sentiment.as_str() {
            "negative" => self.negative_signals = self.negative_signals.saturating_add(1),
            "positive" => self.positive_signals = self.positive_signals.saturating_add(1),
            _ => self.neutral_signals = self.neutral_signals.saturating_add(1),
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
        }
        if self.reference.is_none() {
            self.reference = Some(CaseReference {
                content: signal.content.clone(),
                metadata: signal.metadata.clone(),
                technical: signal.technical.clone(),
            });
        }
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
        let title = build_title(
            category.as_deref(),
            intent.as_deref(),
            &failure_modes,
            &signal_types,
            self.reference.as_ref(),
        );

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
            evidence_strength: round2(evidence),
            quality_score: round2(quality),
            signal_types,
            failure_modes,
        })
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
