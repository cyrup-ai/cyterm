use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{action::Action, config::Config, types::HistoryEntry};

/// Command output view component
pub struct OutputView {
    command_tx: Option<UnboundedSender<Action>>,
    config: Config,
    entries: Vec<HistoryEntry>,
    scroll_position: usize,
    max_entries: usize,
}

impl Default for OutputView {
    fn default() -> Self {
        Self {
            command_tx: None,
            config: Config::default(),
            entries: Vec::new(),
            scroll_position: 0,
            max_entries: 1000,
        }
    }
}

impl OutputView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a new history entry
    pub fn add_entry(&mut self, command: String, output: String, status: String) {
        // Limit the number of entries
        if self.entries.len() >= self.max_entries {
            self.entries.remove(0);
        }

        self.entries.push(HistoryEntry {
            command,
            output,
            status,
            highlighted_output: None,
        });
    }

    /// Update the latest entry's output
    pub fn update_latest(&mut self, output: String) {
        if let Some(entry) = self.entries.last_mut() {
            entry.output = output;
        }
    }

    /// Update the latest entry's status
    pub fn update_latest_status(&mut self, status: String) {
        if let Some(entry) = self.entries.last_mut() {
            entry.status = status;
        }
    }

    /// Scroll up in the output view
    pub fn scroll_up(&mut self) {
        self.scroll_position = self.scroll_position.saturating_add(1);
    }

    /// Scroll down in the output view
    pub fn scroll_down(&mut self) {
        self.scroll_position = self.scroll_position.saturating_sub(1);
    }

    /// Get the entries to display based on scroll position
    fn get_visible_entries(&self) -> Vec<&HistoryEntry> {
        // Return empty if no entries
        if self.entries.is_empty() {
            return Vec::new();
        }

        // Calculate the range of entries to display
        // Newer entries (higher indices) are displayed at the bottom
        let start_idx = if self.scroll_position >= self.entries.len() {
            0
        } else {
            self.entries.len() - self.scroll_position - 1
        };

        // Get a slice of entries
        self.entries.iter().skip(start_idx).collect()
    }
}

impl Component for OutputView {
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
            Action::ScrollUp => {
                self.scroll_up();
            }
            Action::ScrollDown => {
                self.scroll_down();
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Get styles from config
        let normal_style = self
            .config
            .styles
            .get(&crate::app::Mode::Command)
            .and_then(|styles| styles.get("output_fg"))
            .copied()
            .unwrap_or_else(|| Style::default().fg(Color::White));

        let error_style = self
            .config
            .styles
            .get(&crate::app::Mode::Command)
            .and_then(|styles| styles.get("error_fg"))
            .copied()
            .unwrap_or_else(|| Style::default().fg(Color::Red));

        let success_style = self
            .config
            .styles
            .get(&crate::app::Mode::Command)
            .and_then(|styles| styles.get("success_fg"))
            .copied()
            .unwrap_or_else(|| Style::default().fg(Color::Green));

        // Get visible entries
        let visible_entries = self.get_visible_entries();

        // Prepare text for display
        let mut text = vec![];

        for entry in visible_entries {
            // Add command with a prefix
            let status_style = if entry.status.contains("Failed") {
                error_style
            } else if entry.status == "Completed" {
                success_style
            } else {
                normal_style
            };

            // Command line with status indicator
            let command_line = Line::from(vec![
                Span::styled("$ ", normal_style),
                Span::styled(entry.command.clone(), normal_style),
                Span::raw(" "),
                Span::styled(format!("[{}]", entry.status), status_style),
            ]);

            text.push(command_line);

            // Add output lines
            for line in entry.output.lines() {
                let style = if line.contains("ERROR:") {
                    error_style
                } else {
                    normal_style
                };

                text.push(Line::from(Span::styled(line, style)));
            }

            // Add a separator between entries
            text.push(Line::from(Span::raw("")));
        }

        // Create paragraph widget
        let paragraph = Paragraph::new(text)
            .style(normal_style)
            .block(Block::default())
            .wrap(Wrap { trim: false });

        // Render the widget
        frame.render_widget(paragraph, area);

        Ok(())
    }

    // Implement as_any and as_any_mut methods
    crate::impl_component_as_any!(OutputView);
}
