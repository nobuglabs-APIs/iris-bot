mod config;
mod http;
mod mock;
mod models;
mod plans;
mod providers;

use actix_cors::Cors;
use actix_web::{middleware::DefaultHeaders, web, App, HttpServer};
use config::Config;
use sqlx::postgres::PgPoolOptions;
use std::{io, time::Duration};
use tracing_subscriber::EnvFilter;

fn init_tracing() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

#[actix_web::main]
async fn main() -> io::Result<()> {
    init_tracing();
    let config = Config::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "database connection failed");
            io::Error::other("database connection failed")
        })?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "LLM gateway migration failed");
            io::Error::other("LLM gateway migration failed")
        })?;

    let pool = web::Data::new(pool);
    let cors_origins = config.cors_origins.clone();
    let host = config.host.clone();
    let port = config.port;
    let config = web::Data::new(config);

    tracing::info!(%host, port, "iris-bot-llm-gateway listening");
    HttpServer::new(move || {
        let mut cors = Cors::default()
            .allowed_methods(["GET", "POST", "PUT", "OPTIONS"])
            .allow_any_header()
            .max_age(3600);
        if cors_origins.iter().any(|origin| origin == "*") {
            cors = cors.allow_any_origin();
        } else {
            for origin in &cors_origins {
                cors = cors.allowed_origin(origin);
            }
        }
        App::new()
            .app_data(config.clone())
            .app_data(pool.clone())
            .app_data(web::JsonConfig::default().limit(512 * 1024))
            .wrap(DefaultHeaders::new().add(("X-Content-Type-Options", "nosniff")))
            .wrap(cors)
            .configure(http::configure)
    })
    .bind((host.as_str(), port))?
    .run()
    .await
}
