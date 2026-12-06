mod healthcheck;
mod internal_engine;
mod system;

pub(crate) use internal_engine::EngineRuntime;

pub fn configure(config: &mut actix_web::web::ServiceConfig) {
    system::configure(config);
    internal_engine::configure(config);
}

pub fn healthcheck() -> std::io::Result<()> {
    healthcheck::run()
}
