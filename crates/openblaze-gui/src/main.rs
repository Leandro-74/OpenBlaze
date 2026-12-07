//! OpenBlaze desktop entry point.

mod app;

use tracing_subscriber::EnvFilter;

use crate::app::OpenBlaze;

fn main() -> iced::Result {
    init_tracing();

    iced::application(OpenBlaze::default, OpenBlaze::update, OpenBlaze::view)
        .title(|_: &OpenBlaze| "OpenBlaze".to_string())
        .window_size((1100.0, 720.0))
        .run()
}

/// Configures logging from `OPENBLAZE_LOG`, then `RUST_LOG`, then `info`.
fn init_tracing() {
    let filter = std::env::var("OPENBLAZE_LOG")
        .or_else(|_| std::env::var("RUST_LOG"))
        .unwrap_or_else(|_| "info".to_string());
    let filter = EnvFilter::try_new(filter).unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}
