//! Managed LLM plans.
//!
//! A plan describes what a project may consume when it runs on the managed
//! offer: a request rate, daily and monthly token budgets, the maximum size of
//! a single answer, the models it may use, and the internal cost the platform
//! pays for those tokens.
//!
//! Plans are optional. A project without a plan keeps the standalone
//! behaviour: bring-your-own key, no quota, metering only.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

pub const MAX_PLAN_ID_CHARS: usize = 48;
pub const MAX_PLAN_LABEL_CHARS: usize = 80;
pub const MAX_ALLOWED_MODELS: usize = 32;
pub const RATE_LIMIT_WINDOW_SECONDS: i64 = 60;

#[derive(Debug, Clone, FromRow)]
pub struct PlanRow {
    pub id: String,
    pub label: String,
    pub daily_token_limit: i64,
    pub monthly_token_limit: i64,
    pub requests_per_minute: i32,
    pub max_tokens_per_request: i32,
    pub allowed_models: Value,
    pub prompt_micros_per_1k: i64,
    pub completion_micros_per_1k: i64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanView {
    pub id: String,
    pub label: String,
    pub daily_token_limit: i64,
    pub monthly_token_limit: i64,
    pub requests_per_minute: i32,
    pub max_tokens_per_request: i32,
    pub allowed_models: Vec<String>,
    pub prompt_micros_per_1k: i64,
    pub completion_micros_per_1k: i64,
    pub enabled: bool,
}

impl PlanRow {
    pub fn view(&self) -> PlanView {
        PlanView {
            id: self.id.clone(),
            label: self.label.clone(),
            daily_token_limit: self.daily_token_limit,
            monthly_token_limit: self.monthly_token_limit,
            requests_per_minute: self.requests_per_minute,
            max_tokens_per_request: self.max_tokens_per_request,
            allowed_models: allowed_models(&self.allowed_models),
            prompt_micros_per_1k: self.prompt_micros_per_1k,
            completion_micros_per_1k: self.completion_micros_per_1k,
            enabled: self.enabled,
        }
    }

    /// Whether the plan allows the given model. An empty allowlist means the
    /// plan does not restrict models.
    pub fn allows_model(&self, model: &str) -> bool {
        let models = allowed_models(&self.allowed_models);
        if models.is_empty() {
            return true;
        }
        let model = model.trim().to_lowercase();
        models.iter().any(|entry| entry.to_lowercase() == model)
    }

    /// Clamps the requested answer size to the plan ceiling.
    pub fn clamp_max_tokens(&self, requested: Option<i32>) -> Option<i32> {
        if self.max_tokens_per_request <= 0 {
            return requested;
        }
        Some(
            requested
                .unwrap_or(self.max_tokens_per_request)
                .min(self.max_tokens_per_request),
        )
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct ProjectPlanRow {
    pub project_id: Uuid,
    pub plan_id: String,
    pub model_override: String,
    pub managed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectPlanView {
    pub project_id: Uuid,
    pub plan_id: String,
    pub model_override: String,
    pub managed: bool,
    pub plan: PlanView,
}

#[derive(Debug, Deserialize)]
pub struct PlanUpdate {
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub daily_token_limit: Option<i64>,
    #[serde(default)]
    pub monthly_token_limit: Option<i64>,
    #[serde(default)]
    pub requests_per_minute: Option<i32>,
    #[serde(default)]
    pub max_tokens_per_request: Option<i32>,
    #[serde(default)]
    pub allowed_models: Option<Vec<String>>,
    #[serde(default)]
    pub prompt_micros_per_1k: Option<i64>,
    #[serde(default)]
    pub completion_micros_per_1k: Option<i64>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ProjectPlanUpdate {
    pub plan_id: String,
    #[serde(default)]
    pub model_override: Option<String>,
    #[serde(default)]
    pub managed: Option<bool>,
}

/// Why a request was refused by fair use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaError {
    /// Too many requests inside the current minute.
    RateLimited { retry_after: i64 },
    /// The daily token budget is exhausted.
    DailyQuota { used: i64, limit: i64 },
    /// The monthly token budget is exhausted.
    MonthlyQuota { used: i64, limit: i64 },
    /// The model is not part of the plan.
    ModelNotAllowed { model: String },
    /// The managed provider is required but not configured by the operator.
    ManagedProviderUnavailable,
}

impl QuotaError {
    pub fn message(&self) -> String {
        match self {
            Self::RateLimited { .. } => {
                "This project reached the request rate of its plan. Try again shortly.".to_owned()
            }
            Self::DailyQuota { used, limit } => format!(
                "The daily token budget of the plan is exhausted ({used}/{limit} tokens). It resets at midnight UTC."
            ),
            Self::MonthlyQuota { used, limit } => format!(
                "The monthly token budget of the plan is exhausted ({used}/{limit} tokens)."
            ),
            Self::ModelNotAllowed { model } => format!(
                "The model '{model}' is not available in the plan assigned to this project."
            ),
            Self::ManagedProviderUnavailable => {
                "The managed model provider is not configured on this deployment.".to_owned()
            }
        }
    }
}

/// Computes the internal cost of a request, in micro-units of the platform
/// currency. Rounding is applied per request so the sum never drifts below
/// the real cost.
pub fn cost_micros(plan: &PlanRow, prompt_tokens: i32, completion_tokens: i32) -> i64 {
    let prompt = i64::from(prompt_tokens.max(0));
    let completion = i64::from(completion_tokens.max(0));
    let prompt_cost = (prompt * plan.prompt_micros_per_1k + 999) / 1_000;
    let completion_cost = (completion * plan.completion_micros_per_1k + 999) / 1_000;
    prompt_cost + completion_cost
}

pub fn validate_plan_id(id: &str) -> Result<String, String> {
    let id = id.trim().to_lowercase();
    let valid = !id.is_empty()
        && id.len() <= MAX_PLAN_ID_CHARS
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if !valid {
        return Err("id must contain 1 to 48 letters, digits, underscores, or hyphens".to_owned());
    }
    Ok(id)
}

pub fn validate_limits(
    daily_token_limit: i64,
    monthly_token_limit: i64,
    requests_per_minute: i32,
    max_tokens_per_request: i32,
) -> Result<(), String> {
    if !(0..=1_000_000_000).contains(&daily_token_limit) {
        return Err("daily_token_limit must be between 0 and 1000000000".to_owned());
    }
    if !(0..=10_000_000_000).contains(&monthly_token_limit) {
        return Err("monthly_token_limit must be between 0 and 10000000000".to_owned());
    }
    if !(0..=10_000).contains(&requests_per_minute) {
        return Err("requests_per_minute must be between 0 and 10000".to_owned());
    }
    if !(0..=8192).contains(&max_tokens_per_request) {
        return Err("max_tokens_per_request must be between 0 and 8192".to_owned());
    }
    Ok(())
}

pub fn validate_allowed_models(models: &[String]) -> Result<(), String> {
    if models.len() > MAX_ALLOWED_MODELS {
        return Err(format!(
            "allowed_models supports at most {MAX_ALLOWED_MODELS} entries"
        ));
    }
    for model in models {
        let trimmed = model.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 200 {
            return Err("allowed models must be non-empty and at most 200 characters".to_owned());
        }
    }
    Ok(())
}

pub fn validate_model_override(model: &str) -> Result<String, String> {
    let trimmed = model.trim();
    if trimmed.chars().count() > 200 {
        return Err("model_override must contain at most 200 characters".to_owned());
    }
    Ok(trimmed.to_owned())
}

/// Extracts the model allowlist from its JSON representation.
pub fn allowed_models(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|model| model.trim().to_owned())
        .filter(|model| !model.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plan() -> PlanRow {
        PlanRow {
            id: "starter".to_owned(),
            label: "Starter".to_owned(),
            daily_token_limit: 200_000,
            monthly_token_limit: 2_000_000,
            requests_per_minute: 20,
            max_tokens_per_request: 2_000,
            allowed_models: json!(["gpt-4o-mini", "llama-3.1-8b-instant"]),
            prompt_micros_per_1k: 150,
            completion_micros_per_1k: 600,
            enabled: true,
        }
    }

    #[test]
    fn cost_is_derived_from_the_plan_rates() {
        assert_eq!(cost_micros(&plan(), 1_000, 1_000), 750);
        // Partial tokens round up so the platform never undercharges.
        assert_eq!(cost_micros(&plan(), 1, 0), 1);
        assert_eq!(cost_micros(&plan(), 0, 1), 1);
    }

    #[test]
    fn model_allowlist_is_case_insensitive_and_optional() {
        let mut row = plan();
        assert!(row.allows_model("GPT-4O-MINI"));
        assert!(!row.allows_model("gpt-4o"));
        row.allowed_models = json!([]);
        assert!(row.allows_model("any-model"));
    }

    #[test]
    fn max_tokens_are_clamped_to_the_plan_ceiling() {
        let row = plan();
        assert_eq!(row.clamp_max_tokens(Some(8_000)), Some(2_000));
        assert_eq!(row.clamp_max_tokens(None), Some(2_000));
        let mut unlimited = row.clone();
        unlimited.max_tokens_per_request = 0;
        assert_eq!(unlimited.clamp_max_tokens(Some(8_000)), Some(8_000));
    }

    #[test]
    fn plan_ids_and_limits_are_validated() {
        assert!(validate_plan_id("Starter-1").is_ok());
        assert!(validate_plan_id("").is_err());
        assert!(validate_plan_id("has spaces").is_err());
        assert!(validate_limits(0, 0, 0, 0).is_ok());
        assert!(validate_limits(-1, 0, 0, 0).is_err());
        assert!(validate_limits(0, 0, 0, 9_000).is_err());
        assert!(validate_allowed_models(&["gpt-4o".to_owned()]).is_ok());
        assert!(validate_allowed_models(&["".to_owned()]).is_err());
    }
}
