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
    pub request_timeout_seconds: u64,
    pub cors_origins: Vec<String>,
    pub daily_token_limit: i64,
}

impl Config {
    pub fn from_env() -> io::Result<Self> {
        if std::path::Path::new(".env").exists() {
            dotenvy::from_path(".env").map_err(|_| io::Error::other("failed to load .env"))?;
        }

        let database_url = env_value("LLM_GATEWAY_DATABASE_URL")
            .or_else(|| env_value("DATABASE_URL"))
            .ok_or_else(|| io::Error::other("LLM_GATEWAY_DATABASE_URL is required"))?;
        let admin_token = env_value("LLM_ADMIN_TOKEN")
            .ok_or_else(|| io::Error::other("LLM_ADMIN_TOKEN is required"))?;
        let signing_key = env_value("IRIS_INTERNAL_SIGNING_KEY")
            .ok_or_else(|| io::Error::other("IRIS_INTERNAL_SIGNING_KEY is required"))?;
        if signing_key.len() < 16 {
            return Err(io::Error::other(
                "IRIS_INTERNAL_SIGNING_KEY must contain at least 16 bytes",
            ));
        }
        let encryption_key = env_value("LLM_ENCRYPTION_KEY")
            .ok_or_else(|| io::Error::other("LLM_ENCRYPTION_KEY is required"))?;
        let encryption_key = iris_bot_internal::parse_key(&encryption_key, 32)
            .map_err(|error| io::Error::other(error.to_string()))?;

        let port = env_value("LLM_GATEWAY_PORT")
            .unwrap_or_else(|| "8082".to_owned())
            .parse::<u16>()
            .map_err(|_| io::Error::other("LLM_GATEWAY_PORT must be a valid port"))?;
        let cors_origins = env_value("LLM_CORS_ORIGINS")
            .unwrap_or_else(|| "http://localhost:8080,http://127.0.0.1:8080".to_owned())
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();

        Ok(Self {
            database_url,
            host: env_value("LLM_GATEWAY_HOST").unwrap_or_else(|| "0.0.0.0".to_owned()),
            port,
            admin_token,
            signing_key: signing_key.into_bytes(),
            encryption_key,
            request_timeout_seconds: env_value("LLM_TIMEOUT_SECONDS")
                .and_then(|value| value.parse().ok())
                .unwrap_or(120),
            cors_origins,
            daily_token_limit: env_value("LLM_DAILY_TOKEN_LIMIT")
                .and_then(|value| value.parse().ok())
                .unwrap_or(0)
                .max(0),
        })
    }
}

fn env_value(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub fn validate_base_url(value: &str) -> Result<String, String> {
    let url = Url::parse(value).map_err(|_| "base_url must be a valid URL".to_owned())?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("base_url must use http or https".to_owned());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("base_url must not contain credentials".to_owned());
    }
    Ok(value.trim_end_matches('/').to_owned())
}
