use reqwest::{header, Client};
use serde_json::{json, Value};
use std::{env, time::Duration};

const DEFAULT_MODEL: &str = "meta-llama/llama-3.1-8b-instruct";
const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
const GROQ_URL: &str = "https://api.groq.com/openai/v1/chat/completions";

const GROQ_MODELS: &[&str] = &[
    "llama-3.1-8b-instant",
    "llama-3.1-70b-versatile",
    "llama-3.3-70b-versatile",
    "mixtral-8x7b-32768",
    "gemma2-9b-it",
    "llama-guard-3-8b",
    "llama-3.2-1b-preview",
    "llama-3.2-3b-preview",
    "llama-3.2-11b-vision-preview",
    "llama-3.2-90b-vision-preview",
];

const OPENROUTER_MODELS: &[&str] = &[
    "meta-llama/llama-3.1-8b-instruct",
    "meta-llama/llama-3.3-70b-instruct",
    "anthropic/claude-3.5-sonnet",
    "deepseek/deepseek-r1",
    "google/gemini-flash-1.5",
];

pub struct LlmConfig {
    pub model: String,
    pub groq_enrichment_model: String,
    pub openrouter_enrichment_model: String,
    pub primary_provider: String,
    pub fallback_provider: String,
    pub groq_api_key: String,
    pub openrouter_api_key: String,
    pub openai_api_key: String,
    pub openai_base_url: String,
    pub app_url: String,
    pub app_name: String,
    pub timeout_seconds: u64,
}

impl LlmConfig {
    pub fn from_env() -> Self {
        Self {
            model: env_value("IRIS_CHAT_MODEL", DEFAULT_MODEL),
            groq_enrichment_model: env_value("GROQ_ENRICHMENT_MODEL", "llama-3.1-8b-instant"),
            openrouter_enrichment_model: env_value("OPENROUTER_ENRICHMENT_MODEL", DEFAULT_MODEL),
            primary_provider: env_value("LLM_PRIMARY_PROVIDER", "openrouter").to_lowercase(),
            fallback_provider: env_value("LLM_FALLBACK_PROVIDER", "groq").to_lowercase(),
            groq_api_key: env_value("GROQ_API_KEY", ""),
            openrouter_api_key: env_value("OPENROUTER_API_KEY", ""),
            openai_api_key: env_value("OPENAI_API_KEY", ""),
            openai_base_url: env_value("OPENAI_BASE_URL", "https://api.openai.com/v1"),
            app_url: env_value("APP_URL", "http://localhost:8000"),
            app_name: env_value("APP_NAME", "QuickBit Live"),
            timeout_seconds: env_value("LLM_TIMEOUT_SECONDS", "120")
                .parse()
                .unwrap_or(120),
        }
    }
}

pub struct LlmClient {
    http: Client,
    config: LlmConfig,
}

impl LlmClient {
    pub fn from_env() -> Result<Self, reqwest::Error> {
        Self::new(LlmConfig::from_env())
    }

    pub fn new(config: LlmConfig) -> Result<Self, reqwest::Error> {
        let http = Client::builder()
            .timeout(Duration::from_secs(config.timeout_seconds))
            .build()?;
        Ok(Self { http, config })
    }

    /// Call the configured provider with one fallback, then parse a JSON object
    /// from the resulting content. JSON parsing failure does not trigger a
    /// provider retry, matching the Python adapter's behavior.
    pub async fn generate_json(&self, messages: &Value) -> Option<Value> {
        let (provider, model) = self.resolve_model()?;
        let mut response = self.call_provider(&provider, &model, messages).await;

        if response.is_none() && self.config.fallback_provider != provider {
            let fallback_model = self.fallback_model(&self.config.fallback_provider, &model);
            response = self
                .call_provider(&self.config.fallback_provider, &fallback_model, messages)
                .await;
        }

        response.and_then(|text| parse_json_object(&text))
    }

    fn resolve_model(&self) -> Option<(String, String)> {
        let model = self.config.model.trim();
        for provider in ["groq/", "openrouter/", "openai/"] {
            if let Some(model) = model.strip_prefix(provider) {
                let provider = provider.trim_end_matches('/').to_owned();
                return Some((provider, model.to_owned()));
            }
        }

        if self.config.primary_provider == "openrouter" {
            let mapped = match model {
                "llama-3.1-8b-instant" => "meta-llama/llama-3.1-8b-instruct".to_owned(),
                "llama-3.3-70b-versatile" => "meta-llama/llama-3.3-70b-instruct".to_owned(),
                "mixtral-8x7b-32768" => "mistralai/mixtral-8x7b-instruct".to_owned(),
                "gemma2-9b-it" => "google/gemma-2-9b-it".to_owned(),
                _ => model.to_owned(),
            };
            return Some(("openrouter".to_owned(), mapped));
        }
        if GROQ_MODELS.contains(&model) {
            return Some(("groq".to_owned(), model.to_owned()));
        }
        if OPENROUTER_MODELS.contains(&model) {
            return Some(("openrouter".to_owned(), model.to_owned()));
        }
        Some((self.config.primary_provider.clone(), model.to_owned()))
    }

    fn fallback_model(&self, provider: &str, model: &str) -> String {
        if provider == "openrouter" && !model.starts_with("meta-llama/") {
            return self.config.openrouter_enrichment_model.clone();
        }
        if provider == "groq" {
            return self.config.groq_enrichment_model.clone();
        }
        model.to_owned()
    }

    async fn call_provider(&self, provider: &str, model: &str, messages: &Value) -> Option<String> {
        let (url, key) = match provider {
            "groq" => (GROQ_URL.to_owned(), self.config.groq_api_key.as_str()),
            "openrouter" => (
                OPENROUTER_URL.to_owned(),
                self.config.openrouter_api_key.as_str(),
            ),
            "openai" => (
                format!(
                    "{}/chat/completions",
                    self.config.openai_base_url.trim_end_matches('/')
                ),
                self.config.openai_api_key.as_str(),
            ),
            _ => return None,
        };
        if key.is_empty() {
            return None;
        }

        let mut body = json!({
            "model": model,
            "messages": messages,
            "temperature": 0.2,
            "max_tokens": 2048,
        });
        if provider == "groq" {
            body.as_object_mut()?.remove("max_tokens");
            body["max_completion_tokens"] = json!(2048);
        }

        let mut request = self
            .http
            .post(url)
            .header(header::AUTHORIZATION, format!("Bearer {key}"))
            .header(header::CONTENT_TYPE, "application/json")
            .json(&body);
        if provider == "openrouter" {
            request = request
                .header("HTTP-Referer", self.config.app_url.as_str())
                .header("X-Title", self.config.app_name.as_str());
        }

        let response = request.send().await.ok()?.error_for_status().ok()?;
        let payload: Value = response.json().await.ok()?;
        payload
            .get("choices")?
            .as_array()?
            .first()?
            .get("message")?
            .get("content")?
            .as_str()
            .map(str::to_owned)
    }
}

fn parse_json_object(response: &str) -> Option<Value> {
    let cleaned = strip_fences(response);
    if let Ok(value) = serde_json::from_str::<Value>(&cleaned) {
        if value.is_object() {
            return Some(value);
        }
    }

    let start = cleaned.find('{')?;
    let end = cleaned.rfind('}')?;
    if end < start {
        return None;
    }
    let value = serde_json::from_str::<Value>(&cleaned[start..=end]).ok()?;
    value.is_object().then_some(value)
}

fn strip_fences(response: &str) -> String {
    let mut text = response.trim();
    if text.starts_with("```") {
        text = text.trim_start_matches('`');
        if let Some(newline) = text.find('\n') {
            text = &text[newline + 1..];
        }
        text = text.trim_end();
        if text.ends_with("```") {
            text = &text[..text.len() - 3];
        }
    }
    text.trim().to_owned()
}

fn env_value(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_owned())
}
