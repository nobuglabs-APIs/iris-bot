use crate::config::validate_base_url;
use crate::models::ProviderRow;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("provider configuration is incomplete: {0}")]
    Config(String),
    #[error("provider request failed: {0}")]
    Transport(String),
    #[error("provider returned status {status}: {body}")]
    Upstream { status: u16, body: String },
    #[error("provider returned an invalid response")]
    InvalidResponse,
}

impl ProviderError {
    pub fn client_message(&self) -> String {
        match self {
            Self::Config(message) => message.clone(),
            Self::Transport(_) => {
                "Could not connect to the LLM provider. Check its URL and network access.".to_owned()
            }
            Self::Upstream { status: 429, .. } => {
                "The configured provider is rate-limited (HTTP 429). Retry later or select another model/provider.".to_owned()
            }
            Self::Upstream { status, .. } => format!(
                "The configured provider returned HTTP {status}. Check the API key, model, and provider status."
            ),
            Self::InvalidResponse => {
                "The configured provider returned an invalid response. Check the model configuration.".to_owned()
            }
        }
    }
}

pub async fn complete(
    client: &reqwest::Client,
    config: &ProviderRow,
    api_key: Option<String>,
    messages: &Value,
    tools: &Value,
    temperature: Option<f64>,
    max_tokens: Option<i32>,
    timeout_seconds: u64,
) -> Result<Value, ProviderError> {
    if config.provider == "mock" {
        return Ok(crate::mock::complete(&config.model, messages, tools));
    }

    if config.base_url.trim().is_empty() {
        return Err(ProviderError::Config("base_url is required".to_owned()));
    }
    let base_url = validate_base_url(&config.base_url).map_err(ProviderError::Config)?;
    let url = if base_url.ends_with("/chat/completions") {
        base_url
    } else {
        format!("{base_url}/chat/completions")
    };

    let mut payload = json!({
        "model": config.model,
        "messages": messages,
        "stream": false,
        "temperature": temperature.unwrap_or(config.temperature).clamp(0.0, 2.0),
        "max_tokens": max_tokens.unwrap_or(config.max_tokens).clamp(1, 8192),
    });
    if tools.as_array().is_some_and(|items| !items.is_empty()) {
        payload["tools"] = tools.clone();
        payload["tool_choice"] = json!("auto");
    }

    let mut request = client
        .post(&url)
        .timeout(Duration::from_secs(timeout_seconds.max(5)))
        .header("User-Agent", "iris-bot-llm-gateway/0.1")
        .json(&payload);
    if let Some(key) = api_key.filter(|key| !key.trim().is_empty()) {
        request = request.bearer_auth(key);
    }

    let response = request
        .send()
        .await
        .map_err(|error| ProviderError::Transport(error.to_string()))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| ProviderError::Transport(error.to_string()))?;
    if !status.is_success() {
        return Err(ProviderError::Upstream {
            status: status.as_u16(),
            body: truncate(&body, 600),
        });
    }
    let value = serde_json::from_str::<Value>(&body).map_err(|_| ProviderError::InvalidResponse)?;
    if !value
        .get("choices")
        .and_then(Value::as_array)
        .is_some_and(|choices| !choices.is_empty())
    {
        return Err(ProviderError::InvalidResponse);
    }
    Ok(value)
}

pub fn truncate(value: &str, max_chars: usize) -> String {
    let mut output = value.chars().take(max_chars).collect::<String>();
    if value.chars().count() > max_chars {
        output.push('…');
    }
    output
}

pub fn usage_from_response(value: &Value) -> (i32, i32, i32) {
    let usage = value.get("usage");
    let prompt = usage
        .and_then(|usage| usage.get("prompt_tokens"))
        .and_then(Value::as_i64)
        .unwrap_or_default() as i32;
    let completion = usage
        .and_then(|usage| usage.get("completion_tokens"))
        .and_then(Value::as_i64)
        .unwrap_or_default() as i32;
    let total = usage
        .and_then(|usage| usage.get("total_tokens"))
        .and_then(Value::as_i64)
        .unwrap_or((prompt + completion) as i64) as i32;
    (prompt, completion, total)
}
