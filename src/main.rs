mod action;
mod app;
mod cli;
mod components;
mod config;
mod executor;
mod highlighting;
mod logging;
mod message;
mod tui;
mod types;
mod ui;

use app::App;
use clap::Parser;
use color_eyre::eyre::WrapErr;
use config::Config;
use crossterm::{
    execute,
    terminal::{disable_raw_mode, LeaveAlternateScreen},
};
use std::{io, panic};

// Setup the eyre error handling library with proper terminal cleanup
fn setup() -> color_eyre::Result<()> {
    // Set up color_eyre for pretty error reporting
    color_eyre::install()?;

    // Set up panic hook to restore terminal on panic
    let hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // Restore terminal before showing panic
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        hook(info);
    }));

    Ok(())
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    // Initialize error handling
    setup()?;

    // Parse command-line arguments
    let cli = cli::Cli::parse();

    // Initialize logging based on CLI verbosity
    logging::init(&cli)?;

    // Log startup
    tracing::info!(
        "Starting {} v{}",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION")
    );
    tracing::debug!("CLI args: {:?}", cli);

    // Load configuration from file (with embedded defaults as fallback)
    let config = Config::new().wrap_err("Failed to load configuration")?;

    // Create app with custom rates and initial command
    let mut app = App::new_with_rates(cli.tick_rate, cli.frame_rate, cli.command, config)?;

    // Run the application (all logic now in App::run)
    app.run().await?;

    Ok(())
}
