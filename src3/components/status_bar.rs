use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{action::Action, app::Mode, config::Config};

/// Status bar component showing mode and key bindings
pub struct StatusBar {
    command_tx: Option<UnboundedSender<Action>>,
    config: Config,
    current_mode: Mode,
    active_jobs: usize,
}

impl Default for StatusBar {
    fn default() -> Self {
        Self {
            command_tx: None,
            config: Config::default(),
            current_mode: Mode::Home,
            active_jobs: 0,
        }
    }
}

impl StatusBar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the current mode
    pub fn set_mode(&mut self, mode: Mode) {
        self.current_mode = mode;
    }

    /// Set the number of active jobs
    pub fn set_active_jobs(&mut self, count: usize) {
        self.active_jobs = count;
    }
}

impl Component for StatusBar {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> Result<()> {
        self.command_tx = Some(tx);
        Ok(())
    }

    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        match action {
            Action::CommandMode => {
                self.current_mode = Mode::Command;
            }
            Action::JobsMode => {
                self.current_mode = Mode::Jobs;
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Get status bar styles from config
        let status_style = self
            .config
            .styles
            .get(&self.current_mode)
            .and_then(|styles| styles.get("status_bar_fg"))
            .copied()
            .unwrap_or_else(|| Style::default().fg(Color::Black));

        let status_bg = self
            .config
            .styles
            .get(&self.current_mode)
            .and_then(|styles| styles.get("status_bar_bg"))
            .copied()
            .unwrap_or_else(|| Style::default().bg(Color::White));

        let combined_style = status_style.patch(status_bg);

        // Create mode text
        let mode_text = match self.current_mode {
            Mode::Home => "HOME",
            Mode::Command => "COMMAND",
            Mode::Jobs => "JOBS",
        };

        // Create key bindings text based on mode
        let keys_text = match self.current_mode {
            Mode::Home => "q:Quit  ?:Help",
            Mode::Command => "q:Quit  ?:Help  Ctrl+T:ToggleView  ↑/↓:History",
            Mode::Jobs => "q:Quit  ?:Help  Ctrl+T:ToggleView  ↑/↓:Select  Esc:CommandMode",
        };

        // Create jobs count text
        let jobs_text = if self.active_jobs > 0 {
            format!("Jobs: {}", self.active_jobs)
        } else {
            String::from("No active jobs")
        };

        // Create spans for the status line
        let left = Span::styled(format!(" Mode: {} ", mode_text), combined_style);
        let middle = Span::styled(format!(" {} ", keys_text), combined_style);
        let right = Span::styled(format!(" {} ", jobs_text), combined_style);

        // Create a line with the spans
        let line = Line::from(vec![
            left,
            Span::styled(
                " ".repeat(
                    (area.width as usize)
                        .saturating_sub(mode_text.len() + keys_text.len() + jobs_text.len() + 9),
                ),
                combined_style,
            ),
            middle,
            Span::styled(
                " ".repeat(
                    (area.width as usize)
                        .saturating_sub(mode_text.len() + keys_text.len() + jobs_text.len() + 9),
                ),
                combined_style,
            ),
            right,
        ]);

        // Create a paragraph with the line
        let paragraph = Paragraph::new(line)
            .style(combined_style)
            .block(Block::default());

        // Render the paragraph
        frame.render_widget(paragraph, area);

        Ok(())
    }

    // Implement as_any and as_any_mut methods
    crate::impl_component_as_any!(StatusBar);
}
