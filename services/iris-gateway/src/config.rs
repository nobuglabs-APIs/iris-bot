use std::{env, io};
use url::Url;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub host: String,
    pub port: u16,
    pub admin_token: String,
    pub signing_key: Vec<u8>,
    pub encryption_key: Vec<u8>,
    pub engine_base_url: String,
    pub engine_admin_token: String,
    pub gateway_public_url: String,
    pub llm_gateway_url: String,
    pub llm_admin_token: String,
    pub runtime_url: String,
    pub turn_ttl_seconds: i64,
    pub max_tool_rounds: usize,
    pub request_timeout_seconds: u64,
    /// Allows custom tools to target loopback, private, and link-local hosts.
    /// Off by default to limit server-side request forgery; development stacks
    /// that integrate tools on the Docker network can enable it explicitly.
    pub allow_private_tool_urls: bool,
}

impl Config {
    pub fn from_env() -> io::Result<Self> {
        if std::path::Path::new(".env").exists() {
            dotenvy::from_path(".env").map_err(|_| io::Error::other("failed to load .env"))?;
        }

        let database_url = env_value("GATEWAY_DATABASE_URL")
            .or_else(|| env_value("DATABASE_URL"))
            .ok_or_else(|| io::Error::other("GATEWAY_DATABASE_URL is required"))?;
        let admin_token = required("GATEWAY_ADMIN_TOKEN")?;
        let signing_key = required("IRIS_INTERNAL_SIGNING_KEY")?;
        if signing_key.len() < 16 {
            return Err(io::Error::other(
                "IRIS_INTERNAL_SIGNING_KEY must contain at least 16 bytes",
            ));
        }
        let encryption_key = iris_bot_internal::parse_key(&required("GATEWAY_ENCRYPTION_KEY")?, 32)
            .map_err(|error| io::Error::other(error.to_string()))?;

        let port = env_value("GATEWAY_PORT")
            .unwrap_or_else(|| "8088".to_owned())
            .parse::<u16>()
            .map_err(|_| io::Error::other("GATEWAY_PORT must be a valid port"))?;

        Ok(Self {
            database_url,
            host: env_value("GATEWAY_HOST").unwrap_or_else(|| "0.0.0.0".to_owned()),
            port,
            admin_token,
            signing_key: signing_key.into_bytes(),
            encryption_key,
            engine_base_url: normalized_url("ENGINE_BASE_URL", "http://engine:8081")?,
            engine_admin_token: required("ENGINE_ADMIN_TOKEN")?,
            gateway_public_url: normalized_url("GATEWAY_PUBLIC_URL", "http://localhost:8088")?,
            llm_gateway_url: normalized_url("LLM_GATEWAY_URL", "http://llm-gateway:8082")?,
            llm_admin_token: required("LLM_ADMIN_TOKEN")?,
            runtime_url: normalized_url("RUNTIME_URL", "http://runtime:8083")?,
            turn_ttl_seconds: env_value("IRIS_TURN_TTL_SECONDS")
                .and_then(|value| value.parse().ok())
                .unwrap_or(120),
            max_tool_rounds: env_value("IRIS_MAX_TOOL_ROUNDS")
                .and_then(|value| value.parse().ok())
                .unwrap_or(4)
                .clamp(1, 8),
            request_timeout_seconds: env_value("IRIS_REQUEST_TIMEOUT_SECONDS")
                .and_then(|value| value.parse().ok())
                .unwrap_or(60),
            allow_private_tool_urls: matches!(
                env_value("GATEWAY_ALLOW_PRIVATE_TOOL_URLS")
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .as_str(),
                "1" | "true" | "yes" | "on"
            ),
        })
    }
}

fn env_value(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn required(key: &str) -> io::Result<String> {
    env_value(key).ok_or_else(|| io::Error::other(format!("{key} is required")))
}

fn normalized_url(key: &str, default: &str) -> io::Result<String> {
    let value = env_value(key).unwrap_or_else(|| default.to_owned());
    let url =
        Url::parse(&value).map_err(|_| io::Error::other(format!("{key} must be a valid URL")))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(io::Error::other(format!("{key} must use http or https")));
    }
    Ok(value.trim_end_matches('/').to_owned())
}

pub fn valid_origin(origin: &str) -> bool {
    let Ok(url) = Url::parse(origin) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && !origin.ends_with('/')
}
