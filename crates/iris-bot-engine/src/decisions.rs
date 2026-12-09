use crate::CaseSummary;
use serde::{Deserialize, Serialize};

/// Deterministic decision projection derived from one case summary.
///
/// The ID remains the case ID so refreshing the case does not create a new
/// logical decision. User-authored outcome records belong to the control
/// plane and are not stored in this engine projection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecisionSummary {
    pub id: String,
    pub rank: usize,
    pub score: f64,
    pub priority: String,
    pub confidence: f64,
    pub version: u32,
    pub reason: String,
    pub root_cause: Option<String>,
}

/// Apply the legacy deterministic root-cause rules to a case's labels.
pub fn infer_root_cause(category: Option<&str>, intent: Option<&str>) -> Option<String> {
    let category = category.unwrap_or_default().to_lowercase();
    let intent = intent.unwrap_or_default().to_lowercase();
    if category == "login" && intent == "bug" {
        return Some(
            "Probable authentication-flow failure, potentially triggered after password reset."
                .to_owned(),
        );
    }
    if category == "export" && intent == "bug" {
        return Some(
            "Probable export workflow failure in the generation or download path.".to_owned(),
        );
    }
    if intent == "performance" {
        return Some(format!(
            "Probable performance bottleneck in the {} workflow.",
            if category.is_empty() {
                "affected"
            } else {
                &category
            }
        ));
    }
    if intent == "bug" {
        return Some(format!(
            "Probable defect in the {} workflow.",
            if category.is_empty() {
                "affected"
            } else {
                &category
            }
        ));
    }
    None
}

pub fn derive_decision(case: &CaseSummary, confidence: f64) -> DecisionSummary {
    derive_decision_with_evidence(case, confidence, case.evidence_strength)
}

/// Derive a decision using the mean score across the case's evidence items.
pub fn derive_decision_with_evidence(
    case: &CaseSummary,
    confidence: f64,
    evidence: f64,
) -> DecisionSummary {
    let evidence = evidence.clamp(0.0, 1.0);
    let score = round2(
        (case.severity_score * 0.35
            + confidence * 0.20
            + case.recurrence_score * 0.15
            + evidence * 0.15
            + case.impact_score * 0.10
            + case.trend_score * 0.05)
            .clamp(0.0, 1.0),
    );
    let priority = priority(
        score,
        case.severity_score,
        case.recurrence_score,
        case.total_signals,
        evidence,
    );
    let reason = format!(
        "{} related signals, {} negative, severity {:.0}%, recurrence {:.0}%, evidence {:.0}%, trend {:.0}%, confidence {:.0}%.",
        case.total_signals,
        case.negative_signals,
        case.severity_score * 100.0,
        case.recurrence_score * 100.0,
        evidence * 100.0,
        case.trend_score * 100.0,
        confidence * 100.0,
    );

    DecisionSummary {
        id: case.id.clone(),
        rank: 0,
        score,
        priority: priority.to_owned(),
        confidence,
        version: u32::try_from(case.total_signals).unwrap_or(u32::MAX).max(1),
        reason,
        root_cause: infer_root_cause(case.category.as_deref(), case.intent.as_deref()),
    }
}

pub fn rank_decisions(mut decisions: Vec<DecisionSummary>) -> Vec<DecisionSummary> {
    decisions.sort_by(|left, right| {
        priority_order(&right.priority)
            .cmp(&priority_order(&left.priority))
            .then_with(|| right.score.total_cmp(&left.score))
    });
    for (index, decision) in decisions.iter_mut().enumerate() {
        decision.rank = index + 1;
    }
    decisions
}

fn priority(
    score: f64,
    severity: f64,
    recurrence: f64,
    total: usize,
    evidence: f64,
) -> &'static str {
    if score >= 0.78 || (severity >= 0.90 && total >= 3) {
        "critical"
    } else if score >= 0.60 || (severity >= 0.75 && recurrence >= 0.50) {
        "high"
    } else if severity >= 0.80 && evidence >= 0.45 {
        "high"
    } else if score >= 0.40 {
        "medium"
    } else {
        "low"
    }
}

fn priority_order(priority: &str) -> u8 {
    match priority {
        "critical" => 4,
        "high" => 3,
        "medium" => 2,
        "low" => 1,
        _ => 0,
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round_ties_even() / 100.0
}
