mod engine_api;
mod engine_worker;
mod healthcheck;
mod intelligence_refresh;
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
    engine_api::start_workers(pool.clone(), runtime, concurrency);
    intelligence_refresh::start(pool);
}

pub fn healthcheck() -> std::io::Result<()> {
    healthcheck::run()
}
