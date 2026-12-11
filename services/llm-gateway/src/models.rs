use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct ProviderRow {
    pub project_id: Uuid,
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub api_key_enc: Option<String>,
    pub temperature: f64,
    pub max_tokens: i32,
}

#[derive(Debug, Serialize)]
pub struct ProviderView {
    pub project_id: Uuid,
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub has_api_key: bool,
    pub temperature: f64,
    pub max_tokens: i32,
}

impl ProviderRow {
    pub fn view(&self) -> ProviderView {
        ProviderView {
            project_id: self.project_id,
            provider: self.provider.clone(),
            base_url: self.base_url.clone(),
            model: self.model.clone(),
            has_api_key: self.api_key_enc.is_some(),
            temperature: self.temperature,
            max_tokens: self.max_tokens,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ConfigUpdate {
    pub project_id: Uuid,
    pub provider: String,
    pub model: String,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub temperature: Option<f64>,
    #[serde(default)]
    pub max_tokens: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub messages: Value,
    #[serde(default)]
    pub tools: Value,
    #[serde(default)]
    pub temperature: Option<f64>,
    #[serde(default)]
    pub max_tokens: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct TestRequest {
    #[serde(default)]
    pub message: Option<String>,
}

pub const PROVIDERS: &[&str] = &["mock", "openai", "openrouter", "groq", "ollama", "custom"];

pub fn default_base_url(provider: &str) -> &'static str {
    match provider {
        "openai" => "https://api.openai.com/v1",
        "openrouter" => "https://openrouter.ai/api/v1",
        "groq" => "https://api.groq.com/openai/v1",
        "ollama" => "http://host.docker.internal:11434/v1",
        _ => "",
    }
}

pub fn normalize_provider(provider: &str) -> Result<String, String> {
    let normalized = provider.trim().to_lowercase();
    if !PROVIDERS.contains(&normalized.as_str()) {
        return Err(format!("provider must be one of: {}", PROVIDERS.join(", ")));
    }
    Ok(normalized)
}
