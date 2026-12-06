use actix_web::{get, http::StatusCode, web, HttpResponse, Responder};
use serde::Serialize;
use sqlx::PgPool;
use std::path::Path;

const CDN_CACHE_CONTROL: &str =
    "public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800";

#[derive(Serialize)]
struct RootResponse {
    name: &'static str,
    version: &'static str,
    status: &'static str,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

#[derive(Serialize)]
struct PingResponse {
    message: &'static str,
}

#[get("/")]
async fn root() -> impl Responder {
    web::Json(RootResponse {
        name: "QuickBit Live Engine",
        version: "0.2.0",
        status: "running",
    })
}

#[get("/health")]
async fn health() -> impl Responder {
    web::Json(HealthResponse { status: "ok" })
}

#[get("/health/live")]
async fn live() -> impl Responder {
    web::Json(HealthResponse { status: "ok" })
}

#[get("/health/ready")]
async fn ready(pool: web::Data<PgPool>) -> HttpResponse {
    match sqlx::query("SELECT 1").execute(pool.get_ref()).await {
        Ok(_) => HttpResponse::Ok().json(HealthResponse { status: "ok" }),
        Err(error) => {
            tracing::error!(error = %error, "database readiness check failed");
            HttpResponse::build(StatusCode::SERVICE_UNAVAILABLE)
                .json(serde_json::json!({ "status": "unavailable" }))
        }
    }
}

#[get("/ping")]
async fn ping() -> impl Responder {
    web::Json(PingResponse { message: "pong" })
}

async fn serve_script(
    minified: &'static str,
    fallback: &'static str,
) -> std::io::Result<HttpResponse> {
    let path = if Path::new(minified).is_file() {
        minified
    } else {
        fallback
    };
    let contents = tokio::fs::read(path).await?;

    Ok(HttpResponse::Ok()
        .content_type("application/javascript")
        .insert_header(("Cache-Control", CDN_CACHE_CONTROL))
        .insert_header(("Access-Control-Allow-Origin", "*"))
        .body(contents))
}

#[get("/widget.js")]
async fn widget_js() -> std::io::Result<HttpResponse> {
    serve_script("static/widget.min.js", "static/widget.js").await
}

#[get("/iris.js")]
async fn iris_js() -> std::io::Result<HttpResponse> {
    serve_script("static/iris.min.js", "static/iris.js").await
}

pub fn configure(config: &mut web::ServiceConfig) {
    config
        .service(root)
        .service(health)
        .service(live)
        .service(ready)
        .service(ping)
        .service(widget_js)
        .service(iris_js);
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{body, http::StatusCode, test, App};

    #[actix_web::test]
    async fn root_preserves_existing_response_shape() {
        let app = test::init_service(App::new().service(root)).await;
        let response =
            test::call_service(&app, test::TestRequest::get().uri("/").to_request()).await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = body::to_bytes(response.into_body()).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "name": "QuickBit API",
                "version": "0.2.0",
                "status": "running"
            })
        );
    }

    #[actix_web::test]
    async fn health_routes_return_ok() {
        let app = test::init_service(App::new().service(health).service(live).service(ping)).await;

        for path in ["/health", "/health/live"] {
            let response =
                test::call_service(&app, test::TestRequest::get().uri(path).to_request()).await;
            assert_eq!(response.status(), StatusCode::OK);
            let body = body::to_bytes(response.into_body()).await.unwrap();
            let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(json, serde_json::json!({ "status": "ok" }));
        }
    }

    #[actix_web::test]
    async fn ping_preserves_existing_response() {
        let app = test::init_service(App::new().service(ping)).await;
        let response =
            test::call_service(&app, test::TestRequest::get().uri("/ping").to_request()).await;

        assert_eq!(response.status(), StatusCode::OK);
        let body = body::to_bytes(response.into_body()).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json, serde_json::json!({ "message": "pong" }));
    }

    #[actix_web::test]
    async fn script_routes_preserve_cdn_headers_and_serve_assets() {
        let app = test::init_service(App::new().service(widget_js).service(iris_js)).await;

        for path in ["/widget.js", "/iris.js"] {
            let response =
                test::call_service(&app, test::TestRequest::get().uri(path).to_request()).await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                response.headers().get("cache-control").unwrap(),
                CDN_CACHE_CONTROL
            );
            assert_eq!(
                response
                    .headers()
                    .get("access-control-allow-origin")
                    .unwrap(),
                "*"
            );
            assert!(!body::to_bytes(response.into_body())
                .await
                .unwrap()
                .is_empty());
        }
    }
}
