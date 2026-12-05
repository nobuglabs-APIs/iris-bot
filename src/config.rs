use jsonwebtoken::Algorithm;
use std::{env, io, path::Path};
use url::Url;

#[derive(Clone)]
pub struct AppConfig {
    pub database_url: String,
    pub jwt_secret: String,
    pub jwt_algorithm: Algorithm,
    pub email_verify_required: bool,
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

        let database_url = required_env("DATABASE_URL")?;
        let jwt_secret = required_env("JWT_SECRET")?;
        let jwt_algorithm = parse_jwt_algorithm(&env_or("JWT_ALGORITHM", "HS256")?)?;
        let email_verify_required = env_or("EMAIL_VERIFY_REQUIRED", "true")?
            .parse::<bool>()
            .map_err(|_| io::Error::other("EMAIL_VERIFY_REQUIRED must be true or false"))?;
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

        let port = env_or("QUICKBITLIVE_PORT", "8081")?
            .parse::<u16>()
            .map_err(|_| io::Error::other("QUICKBITLIVE_PORT must be a valid port"))?;

        Ok(Self {
            database_url: normalize_database_url(&database_url)?,
            jwt_secret,
            jwt_algorithm,
            email_verify_required,
            cors_origins,
            host: env_or("QUICKBITLIVE_HOST", "0.0.0.0")?,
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

fn env_or(key: &str, default: &str) -> io::Result<String> {
    match env::var(key) {
        Ok(value) => Ok(value),
        Err(env::VarError::NotPresent) => Ok(default.to_owned()),
        Err(env::VarError::NotUnicode(_)) => {
            Err(io::Error::other(format!("{key} must be valid UTF-8")))
        }
    }
}

fn parse_jwt_algorithm(value: &str) -> io::Result<Algorithm> {
    match value {
        "HS256" => Ok(Algorithm::HS256),
        "HS384" => Ok(Algorithm::HS384),
        "HS512" => Ok(Algorithm::HS512),
        _ => Err(io::Error::other(
            "JWT_ALGORITHM must be HS256, HS384, or HS512",
        )),
    }
}

fn normalize_database_url(value: &str) -> io::Result<String> {
    let mut url = Url::parse(value).map_err(|_| io::Error::other("DATABASE_URL is invalid"))?;

    if url.scheme() == "postgresql+asyncpg" {
        url.set_scheme("postgresql")
            .map_err(|_| io::Error::other("DATABASE_URL has an unsupported scheme"))?;
    }

    if !matches!(url.scheme(), "postgres" | "postgresql") {
        return Err(io::Error::other(
            "DATABASE_URL must use a PostgreSQL URL scheme",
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

    #[test]
    fn accepts_supported_hmac_jwt_algorithms_only() {
        assert!(parse_jwt_algorithm("HS256").is_ok());
        assert!(parse_jwt_algorithm("RS256").is_err());
    }
}
