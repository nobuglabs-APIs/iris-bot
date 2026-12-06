mod engine_api;
mod engine_worker;
mod healthcheck;
mod internal_engine;
mod system;

pub(crate) use internal_engine::EngineRuntime;

pub fn configure(config: &mut actix_web::web::ServiceConfig) {
    system::configure(config);
    internal_engine::configure(config);
    engine_api::configure(config);
}

pub fn start_workers(
    pool: sqlx::PgPool,
    runtime: actix_web::web::Data<EngineRuntime>,
    concurrency: usize,
) {
    engine_api::start_workers(pool, runtime, concurrency);
}

pub fn healthcheck() -> std::io::Result<()> {
    healthcheck::run()
}
