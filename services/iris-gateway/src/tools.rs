use crate::{
    config::Config,
    error::GatewayError,
    models::{McpToolRow, ProjectRow, ToolRow, ToolView},
};
use iris_bot_internal::decrypt_secret;
use serde_json::{json, Map, Value};
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};
use tokio_stream::StreamExt;
use url::{Host, Url};

const MAX_TOOL_RESPONSE_BYTES: usize = 64 * 1024;
const MAX_TOOL_DESCRIPTION_CHARS: usize = 1_000;
const MAX_TOOL_URL_CHARS: usize = 2_048;
pub const MAX_TOOL_TIMEOUT_MS: i32 = 30_000;
pub const MIN_TOOL_TIMEOUT_MS: i32 = 1_000;

/// The built-in Engine tools are read-only. Hosts can add their own HTTP tools
/// per project; those are declared with a JSON schema and executed only by the
/// Gateway, never by the browser or the runtime. MCP tools discovered from
/// registered servers are namespaced and exposed next to them.
pub fn catalog(custom_tools: &[ToolRow], mcp_tools: &[McpToolRow]) -> Value {
    let mut tools = engine_catalog();
    for tool in custom_tools.iter().filter(|tool| tool.enabled) {
        tools.push(json!({
            "type": "function",
            "function": {
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.parameters,
            }
        }));
    }
    for tool in mcp_tools.iter().filter(|tool| tool.enabled) {
        tools.push(json!({
            "type": "function",
            "function": {
                "name": tool.qualified_name,
                "description": tool.description,
                "parameters": tool.parameters,
            }
        }));
    }
    Value::Array(tools)
}

fn engine_catalog() -> Vec<Value> {
    vec![
        json!({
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
        }),
        json!({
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
        }),
        json!({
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
        }),
        json!({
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
        }),
    ]
}

pub fn names() -> [&'static str; 4] {
    [
        "get_decisions",
        "get_cases",
        "get_insights",
        "get_recommendations",
    ]
}

pub fn validate_tool_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if !valid {
        return Err(
            "name must contain 1 to 64 letters, digits, underscores, or hyphens".to_owned(),
        );
    }
    if names().contains(&name) {
        return Err(format!(
            "'{name}' is reserved by the built-in Engine tool catalog"
        ));
    }
    if name.starts_with("mcp__") {
        return Err("the mcp__ prefix is reserved for MCP tools".to_owned());
    }
    Ok(())
}

pub fn validate_tool_description(description: &str) -> Result<(), String> {
    let count = description.chars().count();
    if count == 0 || count > MAX_TOOL_DESCRIPTION_CHARS {
        return Err(format!(
            "description must contain between 1 and {MAX_TOOL_DESCRIPTION_CHARS} characters"
        ));
    }
    Ok(())
}

pub fn validate_parameters(parameters: &Value) -> Result<(), String> {
    let Some(object) = parameters.as_object() else {
        return Err("parameters must be a JSON Schema object".to_owned());
    };
    if let Some(kind) = object.get("type").and_then(Value::as_str) {
        if kind != "object" {
            return Err("parameters.type must be \"object\"".to_owned());
        }
    }
    if let Some(properties) = object.get("properties") {
        if !properties.is_object() {
            return Err("parameters.properties must be an object".to_owned());
        }
    }
    if let Some(required) = object.get("required") {
        let valid = required
            .as_array()
            .is_some_and(|items| items.iter().all(Value::is_string));
        if !valid {
            return Err("parameters.required must be an array of strings".to_owned());
        }
    }
    if parameters.to_string().len() > 20_000 {
        return Err("parameters schema is too large".to_owned());
    }
    Ok(())
}

pub fn validate_headers(headers: &Value) -> Result<(), String> {
    let Some(object) = headers.as_object() else {
        return Err("headers must be a JSON object of string values".to_owned());
    };
    if object.len() > 20 {
        return Err("at most 20 headers are allowed".to_owned());
    }
    for (name, value) in object {
        let valid_name = !name.is_empty()
            && name.len() <= 64
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte));
        if !valid_name {
            return Err(format!("header name '{name}' is invalid"));
        }
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "host" | "content-length" | "content-type" | "transfer-encoding" | "connection"
        ) {
            return Err(format!("header '{name}' cannot be set by a tool"));
        }
        let Some(value) = value.as_str() else {
            return Err("header values must be strings".to_owned());
        };
        if value.len() > 2_000 || value.contains(['\r', '\n']) {
            return Err(format!("header '{name}' has an invalid value"));
        }
    }
    Ok(())
}

pub fn validate_tool_url(raw: &str, allow_private: bool) -> Result<Url, String> {
    if raw.chars().count() > MAX_TOOL_URL_CHARS {
        return Err("url is too long".to_owned());
    }
    let url = Url::parse(raw).map_err(|_| "url must be a valid absolute URL".to_owned())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("url must use http or https".to_owned());
    }
    if url.host_str().is_none() {
        return Err("url must include a host".to_owned());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("url must not include credentials".to_owned());
    }
    if url.fragment().is_some() {
        return Err("url must not include a fragment".to_owned());
    }
    if !allow_private {
        match url.host() {
            Some(Host::Domain(host))
                if host.eq_ignore_ascii_case("localhost") || host.ends_with(".localhost") =>
            {
                return Err("private and loopback destinations are disabled".to_owned());
            }
            Some(Host::Ipv4(address)) if is_private_v4(address) => {
                return Err("private and loopback destinations are disabled".to_owned());
            }
            Some(Host::Ipv6(address)) if is_private_v6(address) => {
                return Err("private and loopback destinations are disabled".to_owned());
            }
            _ => {}
        }
    }
    Ok(url)
}

pub fn validate_arguments(schema: &Value, arguments: &Value) -> Result<(), String> {
    let Some(object) = arguments.as_object() else {
        return Err("arguments must be a JSON object".to_owned());
    };
    let Some(schema) = schema.as_object() else {
        return Ok(());
    };
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for name in required.iter().filter_map(Value::as_str) {
            match object.get(name) {
                None | Some(Value::Null) => {
                    return Err(format!("missing required argument '{name}'"));
                }
                Some(_) => {}
            }
        }
    }
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        for (name, property) in properties {
            let Some(value) = object.get(name) else {
                continue;
            };
            if value.is_null() {
                continue;
            }
            if let Some(kind) = property.get("type").and_then(Value::as_str) {
                let valid = match kind {
                    "string" => value.is_string(),
                    "integer" => value.is_i64() || value.is_u64(),
                    "number" => value.is_number(),
                    "boolean" => value.is_boolean(),
                    "object" => value.is_object(),
                    "array" => value.is_array(),
                    "null" => value.is_null(),
                    _ => true,
                };
                if !valid {
                    return Err(format!("argument '{name}' must be of type {kind}"));
                }
            }
        }
    }
    Ok(())
}

pub fn view(app: &Config, tool: &ToolRow) -> ToolView {
    let header_names = stored_headers(app, tool)
        .map(|headers| headers.keys().cloned().collect())
        .unwrap_or_default();
    ToolView {
        id: tool.id,
        project_id: tool.project_id,
        name: tool.name.clone(),
        description: tool.description.clone(),
        parameters: tool.parameters.clone(),
        method: tool.method.clone(),
        url: tool.url.clone(),
        header_names,
        has_headers: !tool.headers_enc.is_empty(),
        enabled: tool.enabled,
        timeout_ms: tool.timeout_ms,
        created_at: tool.created_at,
        updated_at: tool.updated_at,
    }
}

pub async fn execute(
    client: &reqwest::Client,
    app: &Config,
    project: &ProjectRow,
    custom_tools: &[ToolRow],
    name: &str,
    arguments: &Value,
) -> Result<Value, GatewayError> {
    if names().contains(&name) {
        return execute_engine(client, app, project, name, arguments).await;
    }

    let Some(tool) = custom_tools
        .iter()
        .find(|tool| tool.enabled && tool.name == name)
    else {
        return Ok(json!({
            "error": "unknown_tool",
            "message": format!("The tool '{name}' is not available.")
        }));
    };
    execute_custom(app, tool, arguments).await
}

async fn execute_engine(
    client: &reqwest::Client,
    app: &Config,
    project: &ProjectRow,
    name: &str,
    arguments: &Value,
) -> Result<Value, GatewayError> {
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

async fn execute_custom(
    app: &Config,
    tool: &ToolRow,
    arguments: &Value,
) -> Result<Value, GatewayError> {
    if !arguments.is_object() {
        return Ok(json!({
            "error": "invalid_arguments",
            "message": "arguments must be a JSON object"
        }));
    }
    if let Err(message) = validate_arguments(&tool.parameters, arguments) {
        return Ok(json!({"error": "invalid_arguments", "message": message}));
    }
    let url = match validate_tool_url(&tool.url, app.allow_private_tool_urls) {
        Ok(url) => url,
        Err(message) => {
            return Ok(json!({"error": "invalid_tool_url", "message": message}));
        }
    };
    let pinned = if app.allow_private_tool_urls {
        None
    } else {
        match ensure_public_destination(&url).await {
            Ok(pinned) => pinned,
            Err(message) => {
                return Ok(json!({"error": "blocked_destination", "message": message}));
            }
        }
    };
    let headers = match stored_headers(app, tool) {
        Ok(headers) => headers,
        Err(error) => {
            tracing::error!(tool = %tool.name, error = %error, "tool headers could not be decrypted");
            return Ok(json!({
                "error": "tool_misconfigured",
                "message": "The stored headers for this tool could not be read."
            }));
        }
    };

    // Custom tools never follow redirects: a redirect could bypass the
    // destination check performed above. When the destination was resolved,
    // pin it so a second DNS answer cannot redirect the request to a private
    // address (DNS rebinding).
    let mut builder = reqwest::Client::builder()
        .user_agent("iris-bot-gateway/0.1")
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none());
    if let (Some(address), Some(host)) = (pinned, url.host_str()) {
        builder = builder.resolve(host, address);
    }
    let client = builder
        .build()
        .map_err(|error| GatewayError::internal(error, "build tool client"))?;

    let timeout = Duration::from_millis(
        tool.timeout_ms
            .clamp(MIN_TOOL_TIMEOUT_MS, MAX_TOOL_TIMEOUT_MS) as u64,
    );
    let mut request = if tool.method.eq_ignore_ascii_case("GET") {
        let mut target = url;
        {
            let mut query = target.query_pairs_mut();
            if let Some(object) = arguments.as_object() {
                for (key, value) in object {
                    if value.is_null() {
                        continue;
                    }
                    let rendered = match value {
                        Value::String(value) => value.clone(),
                        other => other.to_string(),
                    };
                    query.append_pair(key, &rendered);
                }
            }
        }
        client.get(target)
    } else {
        client.post(url).json(arguments)
    };
    request = request.header("accept", "application/json");
    for (name, value) in headers {
        if let Some(value) = value.as_str() {
            request = request.header(name, value);
        }
    }

    let response = match request.timeout(timeout).send().await {
        Ok(response) => response,
        Err(error) => {
            return Ok(json!({
                "error": "tool_unreachable",
                "message": format!("The tool endpoint could not be reached: {error}")
            }));
        }
    };
    let status = response.status();
    let mut body = Vec::new();
    let mut truncated = false;
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = match chunk {
            Ok(chunk) => chunk,
            Err(error) => {
                return Ok(json!({
                    "error": "tool_response_failed",
                    "message": format!("The tool response failed: {error}")
                }));
            }
        };
        if body.len() + chunk.len() > MAX_TOOL_RESPONSE_BYTES {
            let remaining = MAX_TOOL_RESPONSE_BYTES - body.len();
            body.extend_from_slice(&chunk[..remaining]);
            truncated = true;
            break;
        }
        body.extend_from_slice(&chunk);
    }

    let text = String::from_utf8_lossy(&body).into_owned();
    let payload = serde_json::from_str::<Value>(&text).unwrap_or_else(|_| json!({"text": text}));
    if !status.is_success() {
        return Ok(json!({
            "error": "tool_http_error",
            "status": status.as_u16(),
            "truncated": truncated,
            "body": truncate_value(payload, 4_000),
        }));
    }
    Ok(json!({
        "status": status.as_u16(),
        "truncated": truncated,
        "body": truncate_value(payload, 14_000),
    }))
}

fn stored_headers(app: &Config, tool: &ToolRow) -> Result<Map<String, Value>, String> {
    if tool.headers_enc.is_empty() {
        return Ok(Map::new());
    }
    let raw = decrypt_secret(&app.encryption_key, &tool.headers_enc)
        .map_err(|error| error.to_string())?;
    match serde_json::from_str::<Value>(&raw) {
        Ok(Value::Object(headers)) => Ok(headers),
        _ => Err("stored headers are not a JSON object".to_owned()),
    }
}

pub(crate) async fn ensure_public_destination(url: &Url) -> Result<Option<SocketAddr>, String> {
    let port = url.port_or_known_default().unwrap_or(80);
    match url.host() {
        Some(Host::Ipv4(address)) => {
            if is_private_v4(address) {
                return Err("private and loopback destinations are disabled".to_owned());
            }
        }
        Some(Host::Ipv6(address)) => {
            if is_private_v6(address) {
                return Err("private and loopback destinations are disabled".to_owned());
            }
        }
        Some(Host::Domain(host)) => {
            if host.eq_ignore_ascii_case("localhost") || host.ends_with(".localhost") {
                return Err("private and loopback destinations are disabled".to_owned());
            }
            let mut first = None;
            let addresses = tokio::net::lookup_host((host, port))
                .await
                .map_err(|error| format!("could not resolve the tool host: {error}"))?;
            for address in addresses {
                if is_private_ip(address.ip()) {
                    return Err("private and loopback destinations are disabled".to_owned());
                }
                first.get_or_insert(address);
            }
            return first
                .map(Some)
                .ok_or_else(|| "the tool host did not resolve".to_owned());
        }
        None => return Err("tool URL is missing a host".to_owned()),
    }
    Ok(None)
}

fn is_private_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_private_v4(address),
        IpAddr::V6(address) => is_private_v6(address),
    }
}

fn is_private_v4(address: Ipv4Addr) -> bool {
    let octets = address.octets();
    address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_unspecified()
        || address.is_broadcast()
        || address.is_documentation()
        || address.is_multicast()
        || octets[0] == 0
        || (octets[0] == 100 && (64..=127).contains(&octets[1]))
}

fn is_private_v6(address: Ipv6Addr) -> bool {
    if let Some(mapped) = address.to_ipv4_mapped() {
        return is_private_v4(mapped);
    }
    let segments = address.segments();
    address.is_loopback()
        || address.is_unspecified()
        || address.is_multicast()
        || (segments[0] & 0xfe00) == 0xfc00
        || (segments[0] & 0xffc0) == 0xfe80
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

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(name: &str) -> ToolRow {
        ToolRow {
            id: uuid::Uuid::new_v4(),
            project_id: uuid::Uuid::new_v4(),
            name: name.to_owned(),
            description: "A host tool".to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {"city": {"type": "string"}},
                "required": ["city"]
            }),
            method: "GET".to_owned(),
            url: "https://example.com/tool".to_owned(),
            headers_enc: String::new(),
            enabled: true,
            timeout_ms: 10_000,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn catalog_merges_enabled_custom_tools() {
        let mut disabled = tool("disabled_tool");
        disabled.enabled = false;
        let catalog = catalog(&[tool("weather"), disabled], &[]);
        let tools = catalog.as_array().expect("catalog array");
        assert_eq!(tools.len(), 5);
        assert_eq!(
            tools[4].pointer("/function/name").and_then(Value::as_str),
            Some("weather")
        );
    }

    #[test]
    fn catalog_merges_enabled_mcp_tools() {
        let mcp_tool = McpToolRow {
            id: uuid::Uuid::new_v4(),
            project_id: uuid::Uuid::new_v4(),
            server_id: uuid::Uuid::new_v4(),
            name: "lookup".to_owned(),
            qualified_name: "mcp__shipping__lookup_ab12cd34".to_owned(),
            description: "Look up a shipment".to_owned(),
            parameters: json!({"type": "object", "properties": {}}),
            enabled: true,
            requires_approval: false,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        let catalog = catalog(&[], &[mcp_tool]);
        let tools = catalog.as_array().expect("catalog array");
        assert_eq!(tools.len(), 5);
        assert_eq!(
            tools[4].pointer("/function/name").and_then(Value::as_str),
            Some("mcp__shipping__lookup_ab12cd34")
        );
    }

    #[test]
    fn names_cannot_shadow_builtins() {
        assert!(validate_tool_name("get_decisions").is_err());
        assert!(validate_tool_name("mcp__shipping__lookup").is_err());
        assert!(validate_tool_name("my_tool").is_ok());
        assert!(validate_tool_name("bad name").is_err());
        assert!(validate_tool_name("").is_err());
    }

    #[test]
    fn private_destinations_are_blocked_by_default() {
        assert!(validate_tool_url("http://127.0.0.1:3000/x", false).is_err());
        assert!(validate_tool_url("http://localhost/x", false).is_err());
        assert!(validate_tool_url("http://[::1]/x", false).is_err());
        assert!(validate_tool_url("https://example.com/x", false).is_ok());
        assert!(validate_tool_url("http://127.0.0.1:3000/x", true).is_ok());
        assert!(validate_tool_url("file:///etc/passwd", false).is_err());
        assert!(validate_tool_url("https://user:pass@example.com/x", false).is_err());
    }

    #[test]
    fn arguments_follow_the_declared_schema() {
        let schema = tool("weather").parameters;
        assert!(validate_arguments(&schema, &json!({"city": "Recife"})).is_ok());
        assert!(validate_arguments(&schema, &json!({})).is_err());
        assert!(validate_arguments(&schema, &json!({"city": 3})).is_err());
        assert!(validate_arguments(&schema, &json!([])).is_err());
    }

    #[test]
    fn headers_are_validated_and_protected() {
        assert!(validate_headers(&json!({"Authorization": "Bearer token"})).is_ok());
        assert!(validate_headers(&json!({"Host": "internal"})).is_err());
        assert!(validate_headers(&json!({"X-Key": 3})).is_err());
        assert!(validate_headers(&json!({"X-Key": "line\nbreak"})).is_err());
    }

    #[test]
    fn parameters_must_be_an_object_schema() {
        assert!(validate_parameters(&json!({"type": "object", "properties": {}})).is_ok());
        assert!(validate_parameters(&json!({"type": "string"})).is_err());
        assert!(validate_parameters(&json!({"required": [1]})).is_err());
        assert!(validate_parameters(&json!([])).is_err());
    }
}
