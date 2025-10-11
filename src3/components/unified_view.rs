use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{action::Action, app::Mode, config::Config, types::HistoryEntry};

/// Unified view combining command input and output
pub struct UnifiedView {
    command_tx: Option<UnboundedSender<Action>>,
    config: Config,
    entries: Vec<HistoryEntry>,
    cursor_state: TextCursorState,
    scroll_position: usize,
    max_entries: usize,
    prompt: String,
}

impl Default for UnifiedView {
    fn default() -> Self {
        Self {
            command_tx: None,
            config: Config::default(),
            entries: Vec::new(),
            cursor_state: TextCursorState::new(),
            scroll_position: 0,
            max_entries: 1000,
            prompt: "> ".to_string(),
        }
    }
}

/// Manages text input with cursor position
#[derive(Debug, Clone, PartialEq)]
struct TextCursorState {
    text: String,
    position: usize,
}

impl TextCursorState {
    pub fn new() -> Self {
        Self {
            text: String::new(),
            position: 0,
        }
    }

    pub fn insert_char(&mut self, c: char) {
        self.text.insert(self.position, c);
        self.position += 1;
    }

    pub fn delete_char(&mut self) {
        if self.position < self.text.len() {
            self.text.remove(self.position);
        }
    }

    pub fn backspace(&mut self) {
        if self.position > 0 {
            self.position -= 1;
            self.text.remove(self.position);
        }
    }

    pub fn move_left(&mut self) {
        self.position = self.position.saturating_sub(1);
    }

    pub fn move_right(&mut self) {
        if self.position < self.text.len() {
            self.position += 1;
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.position = 0;
    }
}

impl UnifiedView {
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

    // Command input functions
    pub fn command_text(&self) -> &str {
        &self.cursor_state.text
    }

    pub fn cursor_position(&self) -> usize {
        self.cursor_state.position
    }

    pub fn insert_char(&mut self, c: char) {
        self.cursor_state.insert_char(c);
    }

    pub fn delete_char(&mut self) {
        self.cursor_state.delete_char();
    }

    pub fn backspace(&mut self) {
        self.cursor_state.backspace();
    }

    pub fn move_cursor_left(&mut self) {
        self.cursor_state.move_left();
    }

    pub fn move_cursor_right(&mut self) {
        self.cursor_state.move_right();
    }

    pub fn clear(&mut self) {
        self.cursor_state.clear();
    }

    pub fn execute_command(&mut self) -> Option<String> {
        if self.cursor_state.text.trim().is_empty() {
            return None;
        }

        let command = self.cursor_state.text.clone();
        self.clear();
        Some(command)
    }
}

impl Component for UnifiedView {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> Result<()> {
        self.command_tx = Some(tx);
        Ok(())
    }

    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn handle_key_event(&mut self, key: crossterm::event::KeyEvent) -> Result<Option<Action>> {
        use crossterm::event::KeyCode;

        match key.code {
            KeyCode::Char(c) => {
                self.insert_char(c);
                Ok(None)
            }
            KeyCode::Backspace => {
                self.backspace();
                Ok(None)
            }
            KeyCode::Delete => {
                self.delete_char();
                Ok(None)
            }
            KeyCode::Left => {
                self.move_cursor_left();
                Ok(None)
            }
            KeyCode::Right => {
                self.move_cursor_right();
                Ok(None)
            }
            KeyCode::Enter => {
                if let Some(command) = self.execute_command() {
                    return Ok(Some(Action::RunCommand(command)));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        match action {
            Action::CursorLeft => {
                self.move_cursor_left();
            }
            Action::CursorRight => {
                self.move_cursor_right();
            }
            Action::Backspace => {
                self.backspace();
            }
            Action::Delete => {
                self.delete_char();
            }
            Action::ScrollUp => {
                self.scroll_up();
            }
            Action::ScrollDown => {
                self.scroll_down();
            }
            Action::ExecuteCommand => {
                if let Some(command) = self.execute_command() {
                    return Ok(Some(Action::RunCommand(command)));
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Split the area for history and input
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(1)])
            .split(area);

        // Get styles from config
        // Access styles directly from the Config struct
        let normal_style = self
            .config
            .styles
            .get(&Mode::Command)
            .and_then(|styles| styles.get("output_fg"))
            .unwrap_or(&Style::default().fg(Color::White));

        let error_style = self
            .config
            .styles
            .get(&Mode::Command)
            .and_then(|styles| styles.get("error_fg"))
            .unwrap_or(&Style::default().fg(Color::Red));

        let success_style = self
            .config
            .styles
            .get(&Mode::Command)
            .and_then(|styles| styles.get("success_fg"))
            .unwrap_or(&Style::default().fg(Color::Green));

        let prompt_style = self
            .config
            .styles
            .get(&Mode::Command)
            .and_then(|styles| styles.get("prompt_fg"))
            .unwrap_or(&Style::default().fg(Color::Cyan));

        let command_style = self
            .config
            .styles
            .get(&Mode::Command)
            .and_then(|styles| styles.get("cmd_fg"))
            .unwrap_or(&Style::default().fg(Color::Yellow));

        // Clone styles for use in spans
        let normal_style_copy = *normal_style;
        let error_style_copy = *error_style;
        let success_style_copy = *success_style;
        let prompt_style_copy = *prompt_style;
        let command_style_copy = *command_style;

        // Get visible entries
        let visible_entries = self.get_visible_entries();

        // Prepare text for display
        let mut text = vec![];

        for entry in visible_entries {
            // Add command with a prefix
            let status_style = if entry.status.contains("Failed") {
                error_style_copy
            } else if entry.status == "Completed" {
                success_style_copy
            } else {
                normal_style_copy
            };

            // Command line with status indicator
            let command_line = Line::from(vec![
                Span::styled(self.prompt.clone(), prompt_style_copy),
                Span::styled(entry.command.clone(), command_style_copy),
                Span::raw(" "),
                Span::styled(format!("[{}]", entry.status), status_style),
            ]);

            text.push(command_line);

            // Add output lines
            for line in entry.output.lines() {
                let style = if line.contains("ERROR:") {
                    error_style_copy
                } else {
                    normal_style_copy
                };

                text.push(Line::from(Span::styled(line, style)));
            }

            // Add a separator between entries
            text.push(Line::from(Span::raw("")));
        }

        // Create paragraph widget for history
        let history = Paragraph::new(text)
            .style(normal_style_copy)
            .block(Block::default())
            .wrap(Wrap { trim: false });

        // Create input line
        let prompt_span = Span::styled(self.prompt.clone(), prompt_style_copy);
        let input_span = Span::styled(self.cursor_state.text.clone(), command_style_copy);
        let input_line = Line::from(vec![prompt_span, input_span]);

        // Create paragraph widget for input
        let input = Paragraph::new(input_line)
            .style(normal_style_copy)
            .block(Block::default());

        // Calculate cursor position (prompt length + cursor position)
        let cursor_position = self.prompt.len() + self.cursor_state.position;

        // Render the widgets
        frame.render_widget(history, chunks[0]);
        frame.render_widget(input, chunks[1]);

        // Set the cursor position
        // Use the correct API for the version of ratatui being used
        frame.set_cursor_position(Some((chunks[1].x + cursor_position as u16, chunks[1].y)));

        Ok(())
    }

    // Implement as_any and as_any_mut methods
    crate::impl_component_as_any!(UnifiedView);
}
