mod auth;
mod config;
mod error;
mod http;
mod projects;

use actix_cors::Cors;
use actix_web::{middleware::DefaultHeaders, web, App, HttpResponse, HttpServer};
use config::AppConfig;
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
    if std::env::args().nth(1).as_deref() == Some("--healthcheck") {
        return http::healthcheck();
    }

    init_tracing();
    let config = AppConfig::from_env()?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .map_err(|error| {
            tracing::error!(error = %error, "database connection failed");
            io::Error::other("database connection failed")
        })?;

    let pool = web::Data::new(pool);
    let app_config = web::Data::new(config.clone());
    let engine_runtime = web::Data::new(http::EngineRuntime::from_env()?);
    let cors_origins = config.cors_origins.clone();
    let host = config.host;
    let port = config.port;

    HttpServer::new(move || {
        let mut cors = Cors::default()
            .allowed_methods(["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"])
            .allow_any_header()
            .max_age(3600);
        if cors_origins.iter().any(|origin| origin == "*") {
            cors = cors.allow_any_origin();
        } else {
            for origin in &cors_origins {
                cors = cors.allowed_origin(origin);
            }
        }

        let json_config = web::JsonConfig::default()
            .limit(256 * 1024)
            .error_handler(|_, _| {
                actix_web::error::InternalError::from_response(
                    "invalid JSON body",
                    HttpResponse::UnprocessableEntity()
                        .json(serde_json::json!({ "detail": "Invalid JSON body" })),
                )
                .into()
            });

        App::new()
            .app_data(pool.clone())
            .app_data(app_config.clone())
            .app_data(engine_runtime.clone())
            .app_data(json_config)
            .wrap(
                DefaultHeaders::new()
                    .add(("X-Content-Type-Options", "nosniff"))
                    .add(("X-Frame-Options", "DENY"))
                    .add(("Referrer-Policy", "strict-origin-when-cross-origin")),
            )
            .wrap(cors)
            .configure(http::configure)
            .configure(projects::configure)
    })
    .bind((host.as_str(), port))?
    .run()
    .await
}
