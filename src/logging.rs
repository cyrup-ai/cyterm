use color_eyre::Result;
use tracing_error::ErrorLayer;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::{cli::Cli, config};

lazy_static::lazy_static! {
    pub static ref LOG_ENV: String = format!("{}_LOG_LEVEL", config::PROJECT_NAME.clone());
    pub static ref LOG_FILE: String = format!("{}.log", env!("CARGO_PKG_NAME"));
}

/// Initialize logging based on CLI arguments
pub fn init(cli: &Cli) -> Result<()> {
    let directory = config::get_data_dir();
    std::fs::create_dir_all(directory.clone())?;
    let log_path = directory.join(LOG_FILE.clone());
    let log_file = std::fs::File::create(log_path)?;

    // Determine log level from CLI args
    let default_level = if cli.verbose > 0 {
        match cli.verbose {
            1 => tracing::Level::DEBUG,
            _ => tracing::Level::TRACE,  // 2 or more -v flags
        }
    } else if cli.quiet > 0 {
        match cli.quiet {
            1 => tracing::Level::WARN,
            _ => tracing::Level::ERROR,  // 2 or more -q flags
        }
    } else {
        tracing::Level::INFO  // Default
    };

    let env_filter = EnvFilter::builder()
        .with_default_directive(default_level.into());

    // Environment variables can still override CLI
    // Priority: RUST_LOG > CYTERM_LOG_LEVEL > CLI flags
    let env_filter = env_filter
        .try_from_env()
        .or_else(|_| env_filter.with_env_var(LOG_ENV.clone()).from_env())
        .unwrap_or_else(|_| EnvFilter::new(default_level.to_string()));

    let file_subscriber = fmt::layer()
        .with_file(true)
        .with_line_number(true)
        .with_writer(log_file)
        .with_target(false)
        .with_ansi(false)
        .with_filter(env_filter);

    tracing_subscriber::registry()
        .with(file_subscriber)
        .with(ErrorLayer::default())
        .try_init()?;

    Ok(())
}
