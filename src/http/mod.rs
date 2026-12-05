mod healthcheck;
mod system;

pub use system::configure;

pub fn healthcheck() -> std::io::Result<()> {
    healthcheck::run()
}
