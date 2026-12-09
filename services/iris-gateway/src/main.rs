mod config;
mod error;
mod http;
mod knowledge;
mod mcp;
mod models;
mod ratelimit;
mod tools;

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
        .max_connections(10)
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
            tracing::error!(error = %error, "gateway migration failed");
            io::Error::other("gateway migration failed")
        })?;

    let client = reqwest::Client::builder()
        .user_agent("iris-bot-gateway/0.1")
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|error| io::Error::other(error.to_string()))?;

    let pool = web::Data::new(pool);
    let client = web::Data::new(client);
    let host = config.host.clone();
    let port = config.port;
    let config = web::Data::new(config);

    tracing::info!(%host, port, "iris-bot-gateway listening");
    HttpServer::new(move || {
        App::new()
            .app_data(config.clone())
            .app_data(pool.clone())
            .app_data(client.clone())
            .app_data(web::JsonConfig::default().limit(1024 * 1024))
            .wrap(DefaultHeaders::new().add(("X-Content-Type-Options", "nosniff")))
            .wrap(Cors::permissive())
            .configure(http::configure)
    })
    .bind((host.as_str(), port))?
    .run()
    .await
}
