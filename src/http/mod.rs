mod healthcheck;
mod internal_engine;
mod system;

pub fn configure(config: &mut actix_web::web::ServiceConfig) {
    system::configure(config);
    internal_engine::configure(config);
}

pub fn healthcheck() -> std::io::Result<()> {
    healthcheck::run()
}
