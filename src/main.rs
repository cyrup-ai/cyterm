mod action;
mod app;
mod components;
mod config;
mod executor;
mod highlighting;
mod message;
mod ui;

use action::Action;
use app::App;
use clap::Parser;
use color_eyre::eyre::WrapErr;
use config::Config;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use executor::JobRunner;
use message::CommandOutput;
use ratatui::{backend::CrosstermBackend, prelude::*};
use std::{
    io::{self, stdout},
    panic,
    time::{Duration, Instant},
};
use tokio::sync::mpsc as tokio_mpsc;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Optional command to run immediately
    #[arg(short, long)]
    command: Option<String>,
}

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
    let args = Args::parse();

    // Setup terminal
    enable_raw_mode().wrap_err("Failed to enable raw mode")?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen).wrap_err("Failed to enter alternate screen")?;
    let mut terminal =
        Terminal::new(CrosstermBackend::new(stdout)).wrap_err("Failed to create terminal")?;

    // Create config with default settings
    let config = Config::default();

    // Create app state with config
    let mut app = App::new(config);

    // Create JobRunner and event channel
    let (job_runner, job_rx) = JobRunner::new();

    // Create default session
    let session_id = job_runner
        .create_session("default".to_string())
        .await
        .wrap_err("Failed to create default session")?;

    // If command was provided via args, run it immediately
    if let Some(cmd) = args.command {
        job_runner.send_to_session(&session_id, cmd).await.ok();
    }

    let res = run_app(&mut terminal, &mut app, job_rx, job_runner, session_id).await;

    // Restore terminal
    disable_raw_mode().wrap_err("Failed to disable raw mode")?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)
        .wrap_err("Failed to leave alternate screen")?;
    terminal.show_cursor().wrap_err("Failed to show cursor")?;

    // Save command history before exit
    if let Err(e) = app.save_history() {
        eprintln!("Warning: Failed to save command history: {}", e);
    }

    // Propagate any errors from the run_app function
    if let Err(err) = res {
        return Err(err).wrap_err("Application error");
    }

    Ok(())
}

async fn run_app<B: Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    mut job_rx: tokio_mpsc::UnboundedReceiver<CommandOutput>,
    job_runner: JobRunner,
    session_id: String,
) -> color_eyre::Result<()> {
    loop {
        // Draw UI
        terminal
            .draw(|f| {
                if let Err(e) = ui::ui(f, app) {
                    eprintln!("UI render error: {}", e);
                }
            })
            .map_err(|e| color_eyre::eyre::eyre!("Failed to draw UI: {}", e))?;

        // Check for job updates (non-blocking)
        if let Ok(event) = job_rx.try_recv() {
            match event {
                CommandOutput::Started(job_info) => {
                    app.handle_job_started(job_info);
                }
                CommandOutput::Output { id, screen } => {
                    app.handle_job_output(&id, screen);
                }
                CommandOutput::Completed { id, success } => {
                    app.handle_job_completed(&id, success);
                }
                CommandOutput::Cancelled(id) => {
                    app.handle_job_cancelled(&id);
                }
            }
        }

        // Update the last frame time to ensure smooth throbber animation
        app.last_frame_time = Instant::now();

        // Handle input with error recovery - use a shorter timeout for smoother animations
        let poll_result = match crossterm::event::poll(Duration::from_millis(50)) {
            Ok(result) => result,
            Err(e) => {
                // Just log poll errors but continue
                eprintln!("Warning: Failed to poll events: {}", e);
                false
            }
        };

        if poll_result {
            // Only try to read an event if poll() indicates one is available
            match event::read() {
                Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => {
                    let action = match key.code {
                        KeyCode::Char('q')
                            if key.modifiers.contains(event::KeyModifiers::CONTROL) =>
                        {
                            Some(Action::Quit)
                        }
                        KeyCode::Char('c')
                            if key.modifiers.contains(event::KeyModifiers::CONTROL) =>
                        {
                            Some(Action::Quit)
                        }
                        KeyCode::Char('\n') => Some(Action::InsertNewline),
                        KeyCode::Char(c) => Some(Action::InsertChar(c)),
                        KeyCode::Backspace => Some(Action::Backspace),
                        KeyCode::Delete => Some(Action::Delete),
                        KeyCode::Left => Some(Action::CursorLeft),
                        KeyCode::Right => Some(Action::CursorRight),
                        KeyCode::Up => {
                            if key.modifiers.contains(event::KeyModifiers::CONTROL) {
                                Some(Action::ScrollUp)
                            } else {
                                Some(Action::HistoryPrev)
                            }
                        }
                        KeyCode::Down => {
                            if key.modifiers.contains(event::KeyModifiers::CONTROL) {
                                Some(Action::ScrollDown)
                            } else {
                                Some(Action::HistoryNext)
                            }
                        }
                        KeyCode::PageUp => Some(Action::PageUp),
                        KeyCode::PageDown => Some(Action::PageDown),
                        KeyCode::Tab => {
                            if key.modifiers.contains(event::KeyModifiers::SHIFT)
                                || app.command_input().starts_with('/')
                                || app.command_input().starts_with(':')
                            {
                                Some(Action::CommandComplete)
                            } else {
                                Some(Action::ToggleTab)
                            }
                        }
                        KeyCode::Enter => {
                            if key.modifiers.contains(event::KeyModifiers::SHIFT) {
                                Some(Action::InsertNewline)
                            } else {
                                Some(Action::ExecuteCommand)
                            }
                        }
                        _ => None,
                    };

                    if let Some(action) = action {
                        match action {
                            Action::Quit => {
                                // Save history before exit
                                if let Err(e) = app.save_history() {
                                    eprintln!("Warning: Failed to save command history: {}", e);
                                }
                                return Ok(());
                            }
                            Action::ExecuteCommand => {
                                // Regular Enter submits the command
                                if let Some(cmd) = app.submit_command() {
                                    let job_runner_clone = job_runner.clone();
                                    let session_id_clone = session_id.clone();

                                    tokio::spawn(async move {
                                        if let Err(e) = job_runner_clone
                                            .send_to_session(&session_id_clone, cmd)
                                            .await
                                        {
                                            eprintln!("Failed to send command to session: {}", e);
                                        }
                                    });
                                }
                            }
                            _ => {
                                app.handle_action(action)?;
                            }
                        }
                    }
                }
                Err(e) => {
                    // Just log read errors but continue
                    eprintln!("Warning: Failed to read event: {}", e);
                }
                _ => {} // Ignore other events
            }
        }
    }
}
