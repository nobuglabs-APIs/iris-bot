use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use url::Url;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct ProjectRow {
    pub id: Uuid,
    pub engine_project_id: Uuid,
    pub name: String,
    pub allowed_origins: Value,
    pub widget_key: String,
    pub engine_service_key_enc: String,
    pub assistant_name: String,
    pub system_prompt: String,
    pub instructions: String,
    pub taxonomy: Value,
    pub greeting: String,
    pub chat_rate_limit_per_minute: i32,
    pub visitor_rate_limit_per_minute: i32,
    pub brand_name: String,
    pub brand_primary_color: String,
    pub brand_logo_url: String,
    pub brand_custom_css: Option<String>,
    pub plan_id: Option<String>,
    pub plan_managed: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ProjectView {
    pub id: Uuid,
    pub engine_project_id: Uuid,
    pub name: String,
    pub allowed_origins: Vec<String>,
    pub widget_key: String,
    pub assistant_name: String,
    pub system_prompt: String,
    pub instructions: String,
    pub taxonomy: Value,
    pub greeting: String,
    pub chat_rate_limit_per_minute: i32,
    pub visitor_rate_limit_per_minute: i32,
    pub brand_name: String,
    pub brand_primary_color: String,
    pub brand_logo_url: String,
    pub brand_custom_css: Option<String>,
    pub plan_id: Option<String>,
    pub plan_managed: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ProjectRow {
    pub fn view(&self) -> ProjectView {
        ProjectView {
            id: self.id,
            engine_project_id: self.engine_project_id,
            name: self.name.clone(),
            allowed_origins: origins(&self.allowed_origins),
            widget_key: self.widget_key.clone(),
            assistant_name: self.assistant_name.clone(),
            system_prompt: self.system_prompt.clone(),
            instructions: self.instructions.clone(),
            taxonomy: self.taxonomy.clone(),
            greeting: self.greeting.clone(),
            chat_rate_limit_per_minute: self.chat_rate_limit_per_minute,
            visitor_rate_limit_per_minute: self.visitor_rate_limit_per_minute,
            brand_name: self.brand_name.clone(),
            brand_primary_color: self.brand_primary_color.clone(),
            brand_logo_url: self.brand_logo_url.clone(),
            brand_custom_css: self.brand_custom_css.clone(),
            plan_id: self.plan_id.clone(),
            plan_managed: self.plan_managed,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateProject {
    pub name: String,
    #[serde(default)]
    pub allowed_origins: Vec<String>,
    #[serde(default)]
    pub assistant_name: Option<String>,
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub taxonomy: Option<Value>,
    #[serde(default)]
    pub greeting: Option<String>,
    #[serde(default)]
    pub chat_rate_limit_per_minute: Option<i32>,
    #[serde(default)]
    pub visitor_rate_limit_per_minute: Option<i32>,
    #[serde(default)]
    pub brand_name: Option<String>,
    #[serde(default)]
    pub brand_primary_color: Option<String>,
    #[serde(default)]
    pub brand_logo_url: Option<String>,
    #[serde(default)]
    pub brand_custom_css: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProject {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub allowed_origins: Option<Vec<String>>,
    #[serde(default)]
    pub assistant_name: Option<String>,
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub taxonomy: Option<Value>,
    #[serde(default)]
    pub greeting: Option<String>,
    #[serde(default)]
    pub chat_rate_limit_per_minute: Option<i32>,
    #[serde(default)]
    pub visitor_rate_limit_per_minute: Option<i32>,
    #[serde(default)]
    pub brand_name: Option<String>,
    #[serde(default)]
    pub brand_primary_color: Option<String>,
    #[serde(default)]
    pub brand_logo_url: Option<String>,
    #[serde(default)]
    pub brand_custom_css: Option<String>,
    #[serde(default)]
    pub plan_id: Option<String>,
    #[serde(default)]
    pub plan_managed: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HistoryMessage {
    pub role: String,
    #[serde(default)]
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub message: String,
    #[serde(default)]
    pub project_id: Option<Uuid>,
    #[serde(default)]
    pub conversation_id: Option<Uuid>,
    #[serde(default)]
    pub visitor_id: Option<String>,
    #[serde(default)]
    pub context: Option<Value>,
    /// Only used to bootstrap a brand new conversation from a legacy widget
    /// that does not yet send a conversation id. The Gateway owns history once
    /// the conversation exists.
    #[serde(default)]
    pub history: Vec<HistoryMessage>,
    #[serde(default)]
    pub stream: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct AnalyzeRequest {
    #[serde(default)]
    pub workspace_id: Option<String>,
    #[serde(default)]
    pub anonymous_id: Option<String>,
    #[serde(default)]
    pub events: Vec<Value>,
    #[serde(default)]
    pub context: Value,
}

#[derive(Debug, Deserialize)]
pub struct SignalCreate {
    pub content: String,
    #[serde(default = "default_signal_source")]
    pub source: String,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Debug, Clone, FromRow)]
pub struct ToolRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub method: String,
    pub url: String,
    pub headers_enc: String,
    pub enabled: bool,
    pub timeout_ms: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ToolView {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub method: String,
    pub url: String,
    pub header_names: Vec<String>,
    pub has_headers: bool,
    pub enabled: bool,
    pub timeout_ms: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTool {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub parameters: Option<Value>,
    #[serde(default)]
    pub method: Option<String>,
    pub url: String,
    #[serde(default)]
    pub headers: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub timeout_ms: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTool {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub parameters: Option<Value>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub headers: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub timeout_ms: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct TestTool {
    #[serde(default)]
    pub arguments: Value,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct AuditRow {
    pub id: i64,
    pub conversation_id: Option<Uuid>,
    pub kind: String,
    pub tool_name: Option<String>,
    pub ok: Option<bool>,
    pub latency_ms: Option<i64>,
    pub detail: Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct KnowledgeRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub title: String,
    pub content: String,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateKnowledge {
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateKnowledge {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct McpServerRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub url: String,
    pub headers_enc: String,
    pub enabled: bool,
    pub session_id: String,
    pub protocol_version: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct McpServerView {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub url: String,
    pub header_names: Vec<String>,
    pub has_headers: bool,
    pub enabled: bool,
    pub protocol_version: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct McpToolRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    pub qualified_name: String,
    pub description: String,
    pub parameters: Value,
    pub enabled: bool,
    pub requires_approval: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMcpServer {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub headers: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMcpServer {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub headers: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMcpTool {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub requires_approval: Option<bool>,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct ApprovalRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub conversation_id: Uuid,
    pub tool_name: String,
    pub arguments: Value,
    pub arguments_hash: String,
    pub status: String,
    pub detail: Value,
    pub requested_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    pub consumed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct ConversationRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub visitor_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct MessageRow {
    pub id: i64,
    pub role: String,
    pub content: String,
    pub tool_calls: Option<Value>,
    pub tool_call_id: Option<String>,
    pub name: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ConversationView {
    pub id: Uuid,
    pub visitor_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub message_count: i64,
    pub last_message: Option<String>,
}

pub fn origins(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn default_signal_source() -> String {
    "widget".to_owned()
}

pub fn default_system_prompt(project_name: &str) -> String {
    format!(
        "You are Iris, the assistant embedded in {project_name}. Be concise, warm, and helpful. \
         Answer using the page context and the conversation. When the user asks what to build, fix, \
         or prioritize next, call the get_decisions tool and explain the result instead of inventing \
         metrics. Never claim to have performed actions you did not perform."
    )
}

pub fn default_greeting() -> String {
    "Olá! Sou a Iris. Em que posso ajudar?".to_owned()
}

pub fn validate_brand_name(value: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.chars().count() > 120 {
        return Err("brand_name must contain at most 120 characters".to_owned());
    }
    Ok(())
}

pub fn validate_brand_color(value: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    // Accept hex (#RRGGBB, #RGB) or CSS color names (basic check)
    if trimmed.starts_with('#') {
        let hex = &trimmed[1..];
        if !matches!(hex.len(), 3 | 6) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(
                "brand_primary_color must be a valid hex color (#RRGGBB or #RGB)".to_owned(),
            );
        }
    } else if trimmed.chars().count() > 32 {
        return Err("brand_primary_color must be a valid CSS color or hex".to_owned());
    }
    Ok(())
}

pub fn validate_brand_logo_url(value: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let url = Url::parse(trimmed).map_err(|_| "brand_logo_url must be a valid URL".to_owned())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("brand_logo_url must use http or https".to_owned());
    }
    Ok(())
}

pub fn validate_brand_custom_css(value: &str) -> Result<(), String> {
    if value.chars().count() > 10_000 {
        return Err("brand_custom_css must contain at most 10000 characters".to_owned());
    }
    Ok(())
}

pub fn validate_plan_id(value: &str) -> Result<String, String> {
    let trimmed = value.trim().to_lowercase();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 48
        && trimmed
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if !valid {
        return Err(
            "plan_id must contain 1 to 48 letters, digits, underscores, or hyphens".to_owned(),
        );
    }
    Ok(trimmed)
}
