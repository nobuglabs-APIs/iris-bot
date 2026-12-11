use crate::{
    config::Config,
    error::GatewayError,
    models::{McpServerRow, McpServerView, McpToolRow},
    tools,
};
use iris_bot_internal::decrypt_secret;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
const MCP_TIMEOUT_SECONDS: u64 = 20;
const MAX_MCP_TOOLS: usize = 100;
const MAX_MCP_TOOL_NAME_CHARS: usize = 128;
const MAX_MCP_DESCRIPTION_CHARS: usize = 1_000;

pub fn validate_server_name(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.len() <= 24
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if !valid {
        return Err(
            "name must contain 1 to 24 letters, digits, underscores, or hyphens".to_owned(),
        );
    }
    Ok(())
}

pub fn validate_server_url(raw: &str, allow_private: bool) -> Result<(), String> {
    tools::validate_tool_url(raw, allow_private).map(|_| ())
}

pub fn server_view(app: &Config, server: &McpServerRow) -> McpServerView {
    let header_names = stored_headers(app, server)
        .map(|headers| headers.keys().cloned().collect())
        .unwrap_or_default();
    McpServerView {
        id: server.id,
        project_id: server.project_id,
        name: server.name.clone(),
        url: server.url.clone(),
        header_names,
        has_headers: !server.headers_enc.is_empty(),
        enabled: server.enabled,
        protocol_version: server.protocol_version.clone(),
        created_at: server.created_at,
        updated_at: server.updated_at,
    }
}

pub fn qualified_name(server_name: &str, tool_name: &str) -> String {
    let sanitized = tool_name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' || character == '-' {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    let digest = Sha256::digest(tool_name.as_bytes());
    let hash = digest
        .iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let prefix = format!("mcp__{server_name}__");
    let suffix = format!("_{hash}");
    let available = 64_usize.saturating_sub(prefix.len() + suffix.len()).max(1);
    let mut sanitized = sanitized.chars().take(available).collect::<String>();
    if sanitized.is_empty() {
        sanitized.push('t');
    }
    format!("{prefix}{sanitized}{suffix}")
}

pub fn arguments_hash(arguments: &Value) -> String {
    let canonical = canonical_json(arguments).to_string();
    let digest = Sha256::digest(canonical.as_bytes());
    digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

fn canonical_json(value: &Value) -> Value {
    match value {
        Value::Object(object) => {
            let mut keys = object.keys().collect::<Vec<_>>();
            keys.sort();
            let mut sorted = Map::new();
            for key in keys {
                sorted.insert(key.clone(), canonical_json(&object[key]));
            }
            Value::Object(sorted)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical_json).collect()),
        other => other.clone(),
    }
}

pub async fn load_servers(
    pool: &PgPool,
    project_id: Uuid,
) -> Result<Vec<McpServerRow>, GatewayError> {
    sqlx::query_as::<_, McpServerRow>(
        "SELECT id, project_id, name, url, headers_enc, enabled, session_id, protocol_version, \
         created_at, updated_at FROM gateway_mcp_servers WHERE project_id = $1 \
         ORDER BY created_at, name",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GatewayError::internal(error, "load MCP servers"))
}

pub async fn load_server(
    pool: &PgPool,
    project_id: Uuid,
    server_id: Uuid,
) -> Result<McpServerRow, GatewayError> {
    sqlx::query_as::<_, McpServerRow>(
        "SELECT id, project_id, name, url, headers_enc, enabled, session_id, protocol_version, \
         created_at, updated_at FROM gateway_mcp_servers WHERE id = $1 AND project_id = $2",
    )
    .bind(server_id)
    .bind(project_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GatewayError::internal(error, "load MCP server"))?
    .ok_or_else(|| GatewayError::NotFound("MCP server not found".to_owned()))
}

pub async fn load_tools(pool: &PgPool, project_id: Uuid) -> Result<Vec<McpToolRow>, GatewayError> {
    sqlx::query_as::<_, McpToolRow>(
        "SELECT id, project_id, server_id, name, qualified_name, description, parameters, \
         enabled, requires_approval, created_at, updated_at \
         FROM gateway_mcp_tools WHERE project_id = $1 ORDER BY qualified_name",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GatewayError::internal(error, "load MCP tools"))
}

pub async fn load_server_tools(
    pool: &PgPool,
    project_id: Uuid,
    server_id: Uuid,
) -> Result<Vec<McpToolRow>, GatewayError> {
    sqlx::query_as::<_, McpToolRow>(
        "SELECT id, project_id, server_id, name, qualified_name, description, parameters, \
         enabled, requires_approval, created_at, updated_at \
         FROM gateway_mcp_tools WHERE project_id = $1 AND server_id = $2 ORDER BY name",
    )
    .bind(project_id)
    .bind(server_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GatewayError::internal(error, "load MCP server tools"))
}

pub async fn load_tool(
    pool: &PgPool,
    project_id: Uuid,
    tool_id: Uuid,
) -> Result<McpToolRow, GatewayError> {
    sqlx::query_as::<_, McpToolRow>(
        "SELECT id, project_id, server_id, name, qualified_name, description, parameters, \
         enabled, requires_approval, created_at, updated_at \
         FROM gateway_mcp_tools WHERE id = $1 AND project_id = $2",
    )
    .bind(tool_id)
    .bind(project_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GatewayError::internal(error, "load MCP tool"))?
    .ok_or_else(|| GatewayError::NotFound("MCP tool not found".to_owned()))
}

/// Initializes an MCP session when necessary and returns the session id.
pub async fn ensure_session(
    pool: &PgPool,
    app: &Config,
    server: &McpServerRow,
) -> Result<String, GatewayError> {
    if !server.session_id.is_empty() {
        return Ok(server.session_id.clone());
    }
    let (session_id, protocol) = initialize(app, server).await?;
    sqlx::query(
        "UPDATE gateway_mcp_servers SET session_id = $2, protocol_version = $3, updated_at = now() \
         WHERE id = $1",
    )
    .bind(server.id)
    .bind(&session_id)
    .bind(&protocol)
    .execute(pool)
    .await
    .map_err(|error| GatewayError::internal(error, "store MCP session"))?;
    Ok(session_id)
}

async fn initialize(app: &Config, server: &McpServerRow) -> Result<(String, String), GatewayError> {
    let (response, session_id) = rpc(
        app,
        server,
        "initialize",
        json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": {"name": "iris-bot-gateway", "version": env!("CARGO_PKG_VERSION")}
        }),
        Some(1),
        "",
    )
    .await?;
    let protocol = response
        .pointer("/result/protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(MCP_PROTOCOL_VERSION)
        .to_owned();
    let session_id = session_id.unwrap_or_default();
    // The initialized notification is required by the MCP lifecycle. Servers
    // commonly answer with 202/204 and no JSON body.
    let _ = rpc(
        app,
        server,
        "notifications/initialized",
        json!({}),
        None,
        &session_id,
    )
    .await;
    Ok((session_id, protocol))
}

pub async fn discover(
    pool: &PgPool,
    app: &Config,
    server: &McpServerRow,
) -> Result<Vec<McpToolRow>, GatewayError> {
    let mut session = ensure_session(pool, app, server).await?;
    let (response, _) = match rpc(app, server, "tools/list", json!({}), Some(2), &session).await {
        Ok(value) => value,
        Err(_) => {
            // A stored session can expire between turns. Reinitialize once.
            let (new_session, protocol) = initialize(app, server).await?;
            sqlx::query(
                "UPDATE gateway_mcp_servers SET session_id = $2, protocol_version = $3, \
                 updated_at = now() WHERE id = $1",
            )
            .bind(server.id)
            .bind(&new_session)
            .bind(&protocol)
            .execute(pool)
            .await
            .map_err(|error| GatewayError::internal(error, "refresh MCP session"))?;
            session = new_session;
            rpc(app, server, "tools/list", json!({}), Some(2), &session).await?
        }
    };

    if let Some(error) = response.get("error") {
        return Err(GatewayError::Upstream(format!(
            "MCP server rejected tools/list: {}",
            error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown error")
        )));
    }
    let tools = response
        .pointer("/result/tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if tools.len() > MAX_MCP_TOOLS {
        return Err(GatewayError::Upstream(format!(
            "MCP server exposes more than {MAX_MCP_TOOLS} tools"
        )));
    }

    let mut tx = pool
        .begin()
        .await
        .map_err(|error| GatewayError::internal(error, "begin MCP discovery"))?;
    let mut names = Vec::new();
    for tool in &tools {
        let name = tool
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default();
        if name.is_empty() || name.chars().count() > MAX_MCP_TOOL_NAME_CHARS {
            continue;
        }
        let description = tool
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .take(MAX_MCP_DESCRIPTION_CHARS)
            .collect::<String>();
        let parameters = tool
            .get("inputSchema")
            .cloned()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
        if tools::validate_parameters(&parameters).is_err() {
            continue;
        }
        let qualified = qualified_name(&server.name, name);
        sqlx::query(
            "INSERT INTO gateway_mcp_tools \
             (id, project_id, server_id, name, qualified_name, description, parameters) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (server_id, name) DO UPDATE SET qualified_name = EXCLUDED.qualified_name, \
             description = EXCLUDED.description, parameters = EXCLUDED.parameters, updated_at = now()",
        )
        .bind(Uuid::new_v4())
        .bind(server.project_id)
        .bind(server.id)
        .bind(name)
        .bind(&qualified)
        .bind(&description)
        .bind(&parameters)
        .execute(&mut *tx)
        .await
        .map_err(|error| {
            GatewayError::internal(error, "store discovered MCP tool")
        })?;
        names.push(name.to_owned());
    }
    sqlx::query("DELETE FROM gateway_mcp_tools WHERE server_id = $1 AND NOT (name = ANY($2))")
        .bind(server.id)
        .bind(&names)
        .execute(&mut *tx)
        .await
        .map_err(|error| GatewayError::internal(error, "remove stale MCP tools"))?;
    tx.commit()
        .await
        .map_err(|error| GatewayError::internal(error, "commit MCP discovery"))?;

    load_server_tools(pool, server.project_id, server.id).await
}

pub async fn execute(
    pool: &PgPool,
    app: &Config,
    server: &McpServerRow,
    tool: &McpToolRow,
    arguments: &Value,
) -> Result<Value, GatewayError> {
    if let Err(message) = tools::validate_arguments(&tool.parameters, arguments) {
        return Ok(json!({"error": "invalid_arguments", "message": message}));
    }
    let mut session = ensure_session(pool, app, server).await?;
    let params = json!({"name": tool.name, "arguments": arguments});
    let response = match rpc(app, server, "tools/call", params.clone(), Some(3), &session).await {
        Ok((response, _)) => response,
        Err(_) => {
            let (new_session, protocol) = initialize(app, server).await?;
            sqlx::query(
                "UPDATE gateway_mcp_servers SET session_id = $2, protocol_version = $3, \
                 updated_at = now() WHERE id = $1",
            )
            .bind(server.id)
            .bind(&new_session)
            .bind(&protocol)
            .execute(pool)
            .await
            .map_err(|error| GatewayError::internal(error, "refresh MCP session"))?;
            session = new_session;
            rpc(app, server, "tools/call", params, Some(3), &session)
                .await?
                .0
        }
    };

    if let Some(error) = response.get("error") {
        return Ok(json!({
            "error": "mcp_tool_error",
            "message": error.get("message").and_then(Value::as_str).unwrap_or("MCP tool call failed"),
        }));
    }
    let result = response.get("result").cloned().unwrap_or(Value::Null);
    let is_error = result
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let text = result
        .get("content")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let body = serde_json::from_str::<Value>(&text).unwrap_or_else(|_| json!({"text": text}));
    if is_error {
        return Ok(json!({
            "error": "mcp_tool_error",
            "message": body.get("text").and_then(Value::as_str).unwrap_or("The MCP tool reported an error."),
            "body": body,
        }));
    }
    Ok(json!({
        "status": 200,
        "server": server.name,
        "tool": tool.name,
        "body": body,
    }))
}

async fn rpc(
    app: &Config,
    server: &McpServerRow,
    method: &str,
    params: Value,
    id: Option<i64>,
    session_id: &str,
) -> Result<(Value, Option<String>), GatewayError> {
    let url = tools::validate_tool_url(&server.url, app.allow_private_tool_urls)
        .map_err(GatewayError::BadRequest)?;
    let pinned = if app.allow_private_tool_urls {
        None
    } else {
        tools::ensure_public_destination(&url)
            .await
            .map_err(GatewayError::BadRequest)?
    };
    let mut builder = reqwest::Client::builder()
        .user_agent("iris-bot-gateway/0.1")
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none());
    if let (Some(address), Some(host)) = (pinned, url.host_str()) {
        builder = builder.resolve(host, address);
    }
    let client = builder
        .build()
        .map_err(|error| GatewayError::internal(error, "build MCP client"))?;

    let mut request = client
        .post(url)
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }));
    if !session_id.is_empty() {
        request = request.header("mcp-session-id", session_id);
    }
    for (name, value) in stored_headers(app, server)? {
        if let Some(value) = value.as_str() {
            request = request.header(name, value);
        }
    }
    let response = request
        .timeout(Duration::from_secs(MCP_TIMEOUT_SECONDS))
        .send()
        .await
        .map_err(|error| GatewayError::Upstream(format!("MCP server request failed: {error}")))?;
    let status = response.status();
    let session_id = response
        .headers()
        .get("mcp-session-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let body = response
        .text()
        .await
        .map_err(|error| GatewayError::Upstream(format!("MCP response failed: {error}")))?;
    if id.is_none() && status.is_success() {
        return Ok((Value::Null, session_id));
    }
    if !status.is_success() {
        return Err(GatewayError::Upstream(format!(
            "MCP server returned HTTP {status}: {}",
            body.chars().take(400).collect::<String>()
        )));
    }
    let value = if content_type.contains("text/event-stream") {
        parse_sse(&body)
    } else {
        serde_json::from_str::<Value>(&body).ok()
    }
    .ok_or_else(|| {
        GatewayError::Upstream("MCP server returned an invalid JSON-RPC response".to_owned())
    })?;
    Ok((value, session_id))
}

fn parse_sse(body: &str) -> Option<Value> {
    for event in body.split("\n\n") {
        let data = event
            .lines()
            .filter_map(|line| line.strip_prefix("data:"))
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\n");
        if data.is_empty() {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(&data) {
            if value.get("result").is_some() || value.get("error").is_some() {
                return Some(value);
            }
        }
    }
    None
}

pub fn stored_headers(
    app: &Config,
    server: &McpServerRow,
) -> Result<Map<String, Value>, GatewayError> {
    if server.headers_enc.is_empty() {
        return Ok(Map::new());
    }
    let raw = decrypt_secret(&app.encryption_key, &server.headers_enc)
        .map_err(|error| GatewayError::internal(error, "decrypt MCP headers"))?;
    match serde_json::from_str::<Value>(&raw) {
        Ok(Value::Object(headers)) => Ok(headers),
        _ => Err(GatewayError::Internal(
            "stored MCP headers are not a JSON object".to_owned(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualified_names_are_namespaced_and_bounded() {
        let name = qualified_name("shipping", "get_shipping_quote");
        assert!(name.starts_with("mcp__shipping__get_shipping_quote_"));
        assert!(name.len() <= 64);
        let long = qualified_name("shipping", &"a".repeat(200));
        assert!(long.len() <= 64);
    }

    #[test]
    fn argument_hashes_ignore_key_order() {
        assert_eq!(
            arguments_hash(&json!({"a": 1, "b": {"c": 2, "d": 3}})),
            arguments_hash(&json!({"b": {"d": 3, "c": 2}, "a": 1}))
        );
    }

    #[test]
    fn server_names_are_validated() {
        assert!(validate_server_name("shipping").is_ok());
        assert!(validate_server_name("").is_err());
        assert!(validate_server_name("bad name").is_err());
        assert!(validate_server_name(&"a".repeat(25)).is_err());
    }
}
