use serde_json::{json, Value};
use uuid::Uuid;

/// Deterministic, offline provider used by the standalone demo and tests.
/// It never calls the network and returns OpenAI-compatible responses.
pub fn complete(model: &str, messages: &Value, tools: &Value) -> Value {
    let text = last_user_text(messages);
    let language = detect_language(&text);
    let tool_result = tool_result_after_last_user(messages);

    if tool_result.is_none() {
        if wants_decisions(&text) {
            return tool_call_response(
                model,
                "call_mock_decisions",
                "get_decisions",
                json!({"limit": 3}),
            );
        }
        if let Some(name) = requested_custom_tool(&text, tools) {
            return tool_call_response(model, "call_mock_custom", &name, json!({}));
        }
    }

    let content = if let Some(tool_content) = tool_result {
        let payload = serde_json::from_str::<Value>(&tool_content).unwrap_or(Value::Null);
        if payload.get("data").is_some() {
            summarize_decisions(&tool_content, language)
        } else {
            summarize_tool_result(&payload, language)
        }
    } else {
        generic_reply(language)
    };

    content_response(model, &content)
}

fn wants_decisions(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "build",
        "constru",
        "prioriz",
        "priorit",
        "recommend",
        "recomend",
        "decision",
        "decis",
        "roadmap",
        "next",
        "próxim",
        "proxim",
        "fazer primeiro",
        "fix first",
        "what should",
        "o que devo",
        "o que fazer",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// The offline provider calls a host tool when the user names it explicitly.
/// This keeps the demo deterministic while still exercising the full
/// model -> tool -> model loop through the Gateway.
fn requested_custom_tool(text: &str, tools: &Value) -> Option<String> {
    let lower = text.to_lowercase();
    tools.as_array()?.iter().find_map(|tool| {
        let name = tool.pointer("/function/name")?.as_str()?;
        if [
            "get_decisions",
            "get_cases",
            "get_insights",
            "get_recommendations",
        ]
        .contains(&name)
        {
            return None;
        }
        let name_lower = name.to_lowercase();
        (name_lower.len() >= 3 && lower.contains(&name_lower)).then(|| name.to_owned())
    })
}

fn summarize_tool_result(payload: &Value, language: &str) -> String {
    let body = payload.get("body").unwrap_or(payload);
    let pretty = serde_json::to_string_pretty(body).unwrap_or_default();
    let pretty = truncate(&pretty, 1_500);
    if language == "pt" {
        format!("A ferramenta do projeto devolveu:\n\n```json\n{pretty}\n```")
    } else {
        format!("The project tool returned:\n\n```json\n{pretty}\n```")
    }
}

fn truncate(value: &str, max_chars: usize) -> String {
    let mut output = value.chars().take(max_chars).collect::<String>();
    if value.chars().count() > max_chars {
        output.push('…');
    }
    output
}

fn detect_language(text: &str) -> &'static str {
    let lower = text.to_lowercase();
    if [
        "constru", "prioriz", "decis", "recomend", "próxim", "proxim", "fazer", "devo", "olá",
        "ola",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
    {
        "pt"
    } else {
        "en"
    }
}

fn last_user_text(messages: &Value) -> String {
    messages
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("user"))
        .and_then(|message| message.get("content").and_then(Value::as_str))
        .unwrap_or_default()
        .to_owned()
}

fn tool_result_after_last_user(messages: &Value) -> Option<String> {
    let items = messages.as_array()?;
    let last_user = items
        .iter()
        .rposition(|message| message.get("role").and_then(Value::as_str) == Some("user"))?;
    items
        .iter()
        .skip(last_user + 1)
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("tool"))
        .and_then(|message| message.get("content").and_then(Value::as_str))
        .map(str::to_owned)
}

fn summarize_decisions(tool_content: &str, language: &str) -> String {
    let payload = serde_json::from_str::<Value>(tool_content).unwrap_or(Value::Null);
    let decisions = payload
        .get("data")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    if decisions.is_empty() {
        return if language == "pt" {
            "Ainda não existem decisões ranqueadas para este projeto. Envie alguns sinais pelo widget e volte a perguntar — eu organizo as prioridades assim que houver dados.".to_owned()
        } else {
            "There are no ranked decisions for this project yet. Send a few signals through the widget and ask again — I will turn them into priorities as soon as there is data.".to_owned()
        };
    }

    let mut lines = Vec::new();
    lines.push(if language == "pt" {
        "Com base nos sinais registados, estas são as prioridades:".to_owned()
    } else {
        "Based on the recorded signals, these are the priorities:".to_owned()
    });
    for (index, decision) in decisions.iter().take(5).enumerate() {
        let action = decision
            .pointer("/recommendation/action")
            .and_then(Value::as_str)
            .or_else(|| {
                decision
                    .pointer("/recommendation/title")
                    .and_then(Value::as_str)
            })
            .or_else(|| decision.get("root_cause").and_then(Value::as_str))
            .unwrap_or(if language == "pt" {
                "Investigar o problema"
            } else {
                "Investigate the issue"
            });
        let score = decision
            .get("score")
            .and_then(Value::as_f64)
            .map(|value| format!("{value:.2}"))
            .unwrap_or_else(|| "-".to_owned());
        let priority = decision
            .get("priority")
            .and_then(Value::as_str)
            .unwrap_or("low");
        let reason = decision
            .pointer("/recommendation/reason")
            .and_then(Value::as_str)
            .or_else(|| decision.get("reason").and_then(Value::as_str))
            .unwrap_or_default();
        lines.push(format!(
            "\n{}. **{action}** — score {score}, {}{priority}.\n   {reason}",
            index + 1,
            if language == "pt" {
                "prioridade "
            } else {
                "priority "
            }
        ));
    }
    lines.push(if language == "pt" {
        "\nQueres que eu detalhe o primeiro caso ou sugira um próximo passo?".to_owned()
    } else {
        "\nDo you want me to expand the first case or suggest a next step?".to_owned()
    });
    lines.join("\n")
}

fn generic_reply(language: &str) -> String {
    if language == "pt" {
        "Olá! Sou a Iris, o assistente deste projeto. Posso responder a dúvidas sobre a página e, quando perguntares o que construir a seguir, uso os sinais recolhidos para recomendar prioridades. Este modo é uma demonstração offline: configura um provider real no console para respostas com um LLM.".to_owned()
    } else {
        "Hi! I am Iris, the assistant for this project. I can answer questions about the page, and when you ask what to build next I use the collected signals to recommend priorities. This is the offline demo mode: configure a real provider in the console for full LLM responses.".to_owned()
    }
}

fn tool_call_response(model: &str, call_id: &str, name: &str, arguments: Value) -> Value {
    let id = Uuid::new_v4();
    json!({
        "id": format!("chatcmpl-mock-{id}"),
        "object": "chat.completion",
        "created": chrono::Utc::now().timestamp(),
        "model": model,
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": Value::Null,
                "tool_calls": [{
                    "id": call_id,
                    "type": "function",
                    "function": {
                        "name": name,
                        "arguments": arguments.to_string()
                    }
                }]
            },
            "finish_reason": "tool_calls"
        }],
        "usage": {
            "prompt_tokens": 24,
            "completion_tokens": 18,
            "total_tokens": 42
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_a_named_custom_tool() {
        let tools = json!([
            {"type": "function", "function": {"name": "get_decisions"}},
            {"type": "function", "function": {"name": "lookup_order"}}
        ]);
        let messages = json!([{"role": "user", "content": "Use lookup_order for A-1042"}]);
        let response = complete("mock-iris", &messages, &tools);
        assert_eq!(
            response
                .pointer("/choices/0/message/tool_calls/0/function/name")
                .and_then(Value::as_str),
            Some("lookup_order")
        );
    }

    #[test]
    fn builtins_are_not_selected_by_name() {
        let tools = json!([{"type": "function", "function": {"name": "get_decisions"}}]);
        assert!(requested_custom_tool("call get_decisions", &tools).is_none());
    }

    #[test]
    fn summarizes_a_custom_tool_result() {
        let messages = json!([
            {"role": "user", "content": "Use lookup_order"},
            {"role": "assistant", "content": null, "tool_calls": [{"id": "1", "type": "function", "function": {"name": "lookup_order", "arguments": "{}"}}]},
            {"role": "tool", "tool_call_id": "1", "name": "lookup_order", "content": "{\"status\":200,\"body\":{\"order\":{\"id\":\"A-1042\",\"status\":\"shipped\"}}}"}
        ]);
        let response = complete("mock-iris", &messages, &json!([]));
        let content = response
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(content.contains("A-1042"));
        assert!(content.contains("shipped"));
    }
}

fn content_response(model: &str, content: &str) -> Value {
    let id = Uuid::new_v4();
    let prompt_tokens = 24;
    let completion_tokens = (content.chars().count() / 4).max(1);
    json!({
        "id": format!("chatcmpl-mock-{id}"),
        "object": "chat.completion",
        "created": chrono::Utc::now().timestamp(),
        "model": model,
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": content
            },
            "finish_reason": "stop"
        }],
        "usage": {
            "prompt_tokens": prompt_tokens,
            "completion_tokens": completion_tokens,
            "total_tokens": prompt_tokens + completion_tokens
        }
    })
}
