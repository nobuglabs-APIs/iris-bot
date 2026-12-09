use crate::{config::Config, error::GatewayError, models::ProjectRow};
use iris_bot_internal::decrypt_secret;
use serde_json::{json, Value};
use std::time::Duration;

/// The tool catalogue is deliberately small and read-only. The model can ask
/// the Engine for ranked decisions, cases, insights, and recommendations, but
/// it can never mutate product state.
pub fn catalog() -> Value {
    json!([
        {
            "type": "function",
            "function": {
                "name": "get_decisions",
                "description": "Return the ranked product decisions for this project. Use this whenever the user asks what to build, fix, or prioritize next.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 20,
                            "description": "Maximum number of decisions to return."
                        }
                    },
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "get_cases",
                "description": "Return the most recent aggregated cases (clusters of related signals) for this project.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 20
                        }
                    },
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "get_insights",
                "description": "Return the current insights with confidence, urgency, and supporting evidence.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 20
                        }
                    },
                    "additionalProperties": false
                }
            }
        },
        {
            "type": "function",
            "function": {
                "name": "get_recommendations",
                "description": "Return recommended actions with expected impact, effort, and evidence.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 20
                        }
                    },
                    "additionalProperties": false
                }
            }
        }
    ])
}

pub fn names() -> [&'static str; 4] {
    [
        "get_decisions",
        "get_cases",
        "get_insights",
        "get_recommendations",
    ]
}

pub async fn execute(
    client: &reqwest::Client,
    app: &Config,
    project: &ProjectRow,
    name: &str,
    arguments: &Value,
) -> Result<Value, GatewayError> {
    if !names().contains(&name) {
        return Ok(json!({
            "error": "unknown_tool",
            "message": format!("The tool '{name}' is not available.")
        }));
    }

    let service_key = decrypt_secret(&app.encryption_key, &project.engine_service_key_enc)
        .map_err(|error| GatewayError::internal(error, "decrypt engine service key"))?;
    let limit = arguments
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(5)
        .clamp(1, 20);
    let path = match name {
        "get_decisions" => "/v1/decisions",
        "get_cases" => "/v1/cases",
        "get_insights" => "/v1/insights",
        "get_recommendations" => "/v1/recommendations",
        _ => unreachable!("tool name was validated"),
    };

    let response = client
        .get(format!("{}{path}", app.engine_base_url))
        .query(&[("limit", limit)])
        .header("x-engine-key", service_key)
        .timeout(Duration::from_secs(app.request_timeout_seconds.max(5)))
        .send()
        .await
        .map_err(|error| GatewayError::Upstream(format!("Engine request failed: {error}")))?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| GatewayError::Upstream(format!("Engine response failed: {error}")))?;
    if !status.is_success() {
        tracing::warn!(tool = name, %status, body = %truncate(&body, 400), "engine tool call failed");
        return Ok(json!({
            "error": "engine_unavailable",
            "message": "The project intelligence engine could not answer this tool call."
        }));
    }

    let value = serde_json::from_str::<Value>(&body)
        .map_err(|_| GatewayError::Upstream("Engine returned invalid JSON".to_owned()))?;
    Ok(truncate_value(value, 14_000))
}

/// Submits a signal to the Engine on behalf of the project. Chat turns and
/// meaningful widget events both become signals; this is what closes the loop
/// between conversation and ranked product decisions.
pub async fn submit_signal(
    client: &reqwest::Client,
    app: &Config,
    project: &ProjectRow,
    content: &str,
    source: &str,
    metadata: Value,
) -> Result<Option<String>, GatewayError> {
    let content = content.trim();
    if content.chars().count() < 3 {
        return Ok(None);
    }
    let response = client
        .post(format!("{}/v1/signals", app.engine_base_url))
        .header("x-engine-key", &project.widget_key)
        .timeout(Duration::from_secs(app.request_timeout_seconds.max(5)))
        .json(&json!({
            "content": truncate(content, 5_000),
            "source": source,
            "metadata": metadata,
        }))
        .send()
        .await
        .map_err(|error| GatewayError::Upstream(format!("signal submission failed: {error}")))?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        tracing::warn!(%status, body = %truncate(&body, 400), "engine rejected signal");
        return Ok(None);
    }
    let value = response.json::<Value>().await.map_err(|_| {
        GatewayError::Upstream("Engine returned an invalid signal response".to_owned())
    })?;
    Ok(value.get("id").and_then(Value::as_str).map(str::to_owned))
}

fn truncate_value(value: Value, max_chars: usize) -> Value {
    let serialized = value.to_string();
    if serialized.chars().count() <= max_chars {
        return value;
    }
    json!({
        "truncated": true,
        "note": "The tool result was too large and has been truncated.",
        "preview": truncate(&serialized, max_chars),
    })
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut output = value.chars().take(max_chars).collect::<String>();
    if value.chars().count() > max_chars {
        output.push('…');
    }
    output
}
