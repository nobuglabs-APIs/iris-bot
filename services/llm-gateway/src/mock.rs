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
        if let Some((name, schema)) = requested_custom_tool(&text, tools) {
            let arguments = mock_arguments(&text, &schema);
            return tool_call_response(model, "call_mock_custom", &name, arguments);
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
/// model -> tool -> model loop through the Gateway. MCP tools are exposed
/// under a namespaced identifier, so the bare tool name is matched too.
fn requested_custom_tool(text: &str, tools: &Value) -> Option<(String, Value)> {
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
        let candidates = tool_name_candidates(name);
        let matched = candidates
            .iter()
            .any(|candidate| candidate.len() >= 3 && lower.contains(candidate));
        if !matched {
            return None;
        }
        let schema = tool
            .pointer("/function/parameters")
            .cloned()
            .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
        Some((name.to_owned(), schema))
    })
}

/// Names a visitor is likely to type for a tool. MCP tools are namespaced as
/// `mcp__<server>__<tool>_<hash>`, so the bare tool name is also accepted.
fn tool_name_candidates(name: &str) -> Vec<String> {
    let mut candidates = vec![name.to_lowercase()];
    if let Some(rest) = name.strip_prefix("mcp__") {
        if let Some((_, tail)) = rest.split_once("__") {
            let bare = tail.rsplit_once('_').map(|(head, _)| head).unwrap_or(tail);
            if !bare.is_empty() {
                candidates.push(bare.to_lowercase());
            }
        }
    }
    candidates
}

/// Builds deterministic arguments from the user message so that tools with
/// required parameters still run in the offline demo.
fn mock_arguments(text: &str, schema: &Value) -> Value {
    let mut arguments = serde_json::Map::new();
    let Some(properties) = schema.pointer("/properties").and_then(Value::as_object) else {
        return Value::Object(arguments);
    };
    let required = schema
        .pointer("/required")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut quoted = quoted_values(text);
    for name in required.iter().filter_map(Value::as_str) {
        let Some(property) = properties.get(name) else {
            continue;
        };
        let kind = property
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("string");
        let value = match kind {
            "integer" | "number" => first_number(text)
                .map(|value| json!(value))
                .unwrap_or(json!(1)),
            "boolean" => json!(true),
            "array" => json!([]),
            "object" => json!({}),
            _ => {
                let value = quoted
                    .first()
                    .cloned()
                    .unwrap_or_else(|| text.trim().to_owned());
                if !quoted.is_empty() {
                    quoted.remove(0);
                }
                json!(value)
            }
        };
        arguments.insert(name.to_owned(), value);
    }
    Value::Object(arguments)
}

fn quoted_values(text: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(['"', '\'']) {
        let quote = rest.as_bytes()[start] as char;
        let tail = &rest[start + 1..];
        if let Some(end) = tail.find(quote) {
            let value = tail[..end].trim();
            if !value.is_empty() {
                values.push(value.to_owned());
            }
            rest = &tail[end + 1..];
        } else {
            rest = tail;
        }
    }
    values
}

fn first_number(text: &str) -> Option<f64> {
    let mut current = String::new();
    for character in text.chars() {
        if character.is_ascii_digit()
            || character == '.'
            || (character == '-' && current.is_empty())
        {
            current.push(character);
        } else if !current.is_empty() {
            if let Ok(value) = current.parse::<f64>() {
                return Some(value);
            }
            current.clear();
        }
    }
    current.parse::<f64>().ok()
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
    fn calls_a_namespaced_mcp_tool_by_bare_name() {
        let tools = json!([
            {"type": "function", "function": {"name": "get_decisions"}},
            {"type": "function", "function": {"name": "mcp__demo__search_orders_1a2b3c4d"}}
        ]);
        let messages = json!([{"role": "user", "content": "Please use search_orders now"}]);
        let response = complete("mock-iris", &messages, &tools);
        assert_eq!(
            response
                .pointer("/choices/0/message/tool_calls/0/function/name")
                .and_then(Value::as_str),
            Some("mcp__demo__search_orders_1a2b3c4d")
        );
    }

    #[test]
    fn builds_arguments_for_required_parameters() {
        let schema = json!({
            "type": "object",
            "properties": {"query": {"type": "string"}},
            "required": ["query"]
        });
        let arguments = mock_arguments("find order \"A-1042\" please", &schema);
        assert_eq!(
            arguments.get("query").and_then(Value::as_str),
            Some("A-1042")
        );
    }

    #[test]
    fn assigns_distinct_quoted_values_to_parameters() {
        let schema = json!({
            "type": "object",
            "properties": {
                "order_id": {"type": "string"},
                "summary": {"type": "string"}
            },
            "required": ["order_id", "summary"]
        });
        let arguments = mock_arguments(
            "create ticket for \"A-1042\" with summary \"Damaged box\"",
            &schema,
        );
        assert_eq!(
            arguments.get("order_id").and_then(Value::as_str),
            Some("A-1042")
        );
        assert_eq!(
            arguments.get("summary").and_then(Value::as_str),
            Some("Damaged box")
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
