use std::{env, io, path::Path};
use url::Url;

#[derive(Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub engine_admin_token: String,
    pub engine_internal_token: Option<String>,
    pub embedding_service_url: Option<String>,
    pub engine_embedding_token: Option<String>,
    pub worker_concurrency: usize,
    pub cors_origins: Vec<String>,
    pub host: String,
    pub port: u16,
}

impl AppConfig {
    pub fn from_env() -> io::Result<Self> {
        if Path::new(".env").exists() {
            dotenvy::from_path(".env")
                .map_err(|_| io::Error::other("failed to load the .env configuration"))?;
        }

        let database_url = required_env("ENGINE_DATABASE_URL")?;
        let engine_admin_token = required_env("ENGINE_ADMIN_TOKEN")?;
        let engine_internal_token = env_or("ENGINE_INTERNAL_TOKEN", "")?.trim().to_owned();
        let embedding_service_url = optional_env("EMBEDDING_SERVICE_URL")?;
        let engine_embedding_token =
            optional_env("ENGINE_EMBEDDING_TOKEN")?.filter(|token| !token.trim().is_empty());
        let embedding_service_url = match (embedding_service_url, &engine_embedding_token) {
            (Some(url), Some(_)) => Some(normalize_http_endpoint(&url, "EMBEDDING_SERVICE_URL")?),
            (None, None) => None,
            _ => {
                return Err(io::Error::other(
                    "EMBEDDING_SERVICE_URL and ENGINE_EMBEDDING_TOKEN must be configured together",
                ))
            }
        };
        let worker_concurrency = env_or("ENGINE_WORKER_CONCURRENCY", "4")?
            .parse::<usize>()
            .map_err(|_| {
                io::Error::other("ENGINE_WORKER_CONCURRENCY must be a positive integer")
            })?;
        if !(1..=32).contains(&worker_concurrency) {
            return Err(io::Error::other(
                "ENGINE_WORKER_CONCURRENCY must be between 1 and 32",
            ));
        }
        let cors_origins = env_or("CORS_ORIGINS", "*")?
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();

        if cors_origins.is_empty() {
            return Err(io::Error::other(
                "CORS_ORIGINS must contain at least one origin",
            ));
        }

        let port = env_or_legacy("IRIS_BOT_PORT", "QUICKBITLIVE_PORT", "8081")?
            .parse::<u16>()
            .map_err(|_| io::Error::other("IRIS_BOT_PORT must be a valid port"))?;

        Ok(Self {
            database_url: normalize_database_url(&database_url)?,
            engine_admin_token,
            engine_internal_token: (!engine_internal_token.is_empty())
                .then_some(engine_internal_token),
            embedding_service_url,
            engine_embedding_token,
            worker_concurrency,
            cors_origins,
            host: env_or_legacy("IRIS_BOT_HOST", "QUICKBITLIVE_HOST", "0.0.0.0")?,
            port,
        })
    }
}

fn required_env(key: &str) -> io::Result<String> {
    let value = env_or(key, "")?;
    if value.trim().is_empty() {
        return Err(io::Error::other(format!("{key} is required")));
    }
    Ok(value)
}

fn optional_env(key: &str) -> io::Result<Option<String>> {
    let value = env_or(key, "")?;
    Ok((!value.trim().is_empty()).then_some(value))
}

fn normalize_http_endpoint(value: &str, name: &str) -> io::Result<String> {
    let url = Url::parse(value)
        .map_err(|_| io::Error::other(format!("{name} must be an absolute HTTP(S) URL")))?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(io::Error::other(format!(
            "{name} must be an HTTP(S) URL without credentials, query, or fragment"
        )));
    }
    Ok(url.into())
}

fn env_or(key: &str, default: &str) -> io::Result<String> {
    match env::var(key) {
        Ok(value) => Ok(value),
        Err(env::VarError::NotPresent) => Ok(default.to_owned()),
        Err(env::VarError::NotUnicode(_)) => {
            Err(io::Error::other(format!("{key} must be valid UTF-8")))
        }
    }
}

/// Reads the Iris-Bot variable first, then the legacy QuickBit Live name while
/// existing deployments migrate. Remove the fallback after the compatibility
/// window.
fn env_or_legacy(primary: &str, legacy: &str, default: &str) -> io::Result<String> {
    match env::var(primary) {
        Ok(value) => Ok(value),
        Err(env::VarError::NotPresent) => env_or(legacy, default),
        Err(env::VarError::NotUnicode(_)) => {
            Err(io::Error::other(format!("{primary} must be valid UTF-8")))
        }
    }
}

fn normalize_database_url(value: &str) -> io::Result<String> {
    let mut url =
        Url::parse(value).map_err(|_| io::Error::other("ENGINE_DATABASE_URL is invalid"))?;

    if url.scheme() == "postgresql+asyncpg" {
        url.set_scheme("postgresql")
            .map_err(|_| io::Error::other("ENGINE_DATABASE_URL has an unsupported scheme"))?;
    }

    if !matches!(url.scheme(), "postgres" | "postgresql") {
        return Err(io::Error::other(
            "ENGINE_DATABASE_URL must use a PostgreSQL URL scheme",
        ));
    }

    let mut query = Vec::new();
    let mut ssl_mode = None;
    for (key, value) in url.query_pairs() {
        if key == "ssl" {
            ssl_mode = Some(value.into_owned());
        } else {
            query.push((key.into_owned(), value.into_owned()));
        }
    }

    if !query.iter().any(|(key, _)| key == "sslmode") {
        if let Some(mode) = ssl_mode {
            query.push(("sslmode".to_owned(), mode));
        }
    }

    url.set_query(None);
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(
            query
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        );
    }

    Ok(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_python_postgres_url_for_sqlx() {
        let normalized = normalize_database_url(
            "postgresql+asyncpg://user:pass@db.example/app?ssl=require&connect_timeout=10",
        )
        .unwrap();

        assert!(normalized.starts_with("postgresql://"));
        assert!(normalized.contains("sslmode=require"));
        assert!(normalized.contains("connect_timeout=10"));
    }

    #[test]
    fn rejects_non_postgres_database_urls() {
        assert!(normalize_database_url("sqlite://local.db").is_err());
    }
}
