use crate::app::types::Mode;
use ratatui::style::{Color, Style};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Configuration for the terminal application
#[derive(Debug, Clone)]
pub struct Config {
    /// The tick rate for the application
    pub tick_rate: Duration,
    /// The path to store job logs
    pub log_dir: PathBuf,
    /// Whether to show the FPS counter
    pub show_fps: bool,
    /// Maximum number of commands to keep in history
    pub max_history: usize,
    /// Maximum number of output lines to keep in buffer
    pub max_output_buffer: usize,
    /// Whether to enable syntax highlighting
    pub syntax_highlighting: bool,
    /// Default shell to use for commands
    pub default_shell: String,
    /// Component styles by mode (with named sub-styles)
    pub styles: HashMap<Mode, HashMap<String, Style>>,
}

impl Default for Config {
    fn default() -> Self {
        let mut styles = HashMap::new();

        // Default styles for each mode
        for mode in &[
            Mode::Normal,
            Mode::Insert,
            Mode::Home,
            Mode::Command,
            Mode::Jobs,
        ] {
            let mut mode_styles = HashMap::new();

            // Add default styles for job view
            if *mode == Mode::Jobs {
                mode_styles.insert(
                    "selected_job_bg".to_string(),
                    Style::default().bg(Color::Cyan).fg(Color::Black),
                );
                mode_styles.insert(
                    "job_running_fg".to_string(),
                    Style::default().fg(Color::Yellow),
                );
                mode_styles.insert(
                    "job_completed_fg".to_string(),
                    Style::default().fg(Color::Green),
                );
                mode_styles.insert("job_failed_fg".to_string(), Style::default().fg(Color::Red));
                mode_styles.insert(
                    "job_cancelled_fg".to_string(),
                    Style::default().fg(Color::Gray),
                );
            }

            // Add default styles for command mode
            if *mode == Mode::Command {
                mode_styles.insert("prompt".to_string(), Style::default().fg(Color::Cyan));
                mode_styles.insert("input".to_string(), Style::default().fg(Color::White));
                mode_styles.insert(
                    "cursor".to_string(),
                    Style::default().bg(Color::White).fg(Color::Black),
                );
            }

            styles.insert(*mode, mode_styles);
        }

        Self {
            tick_rate: Duration::from_millis(250),
            log_dir: PathBuf::from("job_logs"),
            show_fps: false,
            max_history: 1000,
            max_output_buffer: 10000,
            syntax_highlighting: true,
            default_shell: if cfg!(windows) {
                "cmd".to_string()
            } else {
                "bash".to_string()
            },
            styles,
        }
    }
}

impl Config {
    /// Create a new configuration with default settings
    pub fn new() -> Self {
        Self::default()
    }

    /// Get a style for a specific mode and style name
    pub fn get_style(&self, mode: Mode, style_name: &str) -> Option<Style> {
        self.styles
            .get(&mode)
            .and_then(|mode_styles| mode_styles.get(style_name))
            .copied()
    }

    /// Get a style with a fallback default
    pub fn get_style_or(&self, mode: Mode, style_name: &str, default: Style) -> Style {
        self.get_style(mode, style_name).unwrap_or(default)
    }
}
