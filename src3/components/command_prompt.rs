use color_eyre::Result;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{prelude::*, widgets::*};
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{action::Action, config::Config, types::CursorState};

/// Command prompt component with cursor and input handling
pub struct CommandPrompt {
    command_tx: Option<UnboundedSender<Action>>,
    config: Config,
    cursor_state: CursorState,
    prompt: String,
}

impl Default for CommandPrompt {
    fn default() -> Self {
        Self {
            command_tx: None,
            config: Config::default(),
            cursor_state: CursorState::new(),
            prompt: "> ".to_string(),
        }
    }
}

impl CommandPrompt {
    pub fn new() -> Self {
        Self::default()
    }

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

impl Component for CommandPrompt {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> Result<()> {
        self.command_tx = Some(tx);
        Ok(())
    }

    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn handle_key_event(&mut self, key: KeyEvent) -> Result<Option<Action>> {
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
        // Get the command prompt style from config
        let prompt_style = Style::default().fg(Color::Cyan);

        // Get the command text style from config
        let command_style = Style::default().fg(Color::Yellow);

        // Create styled text spans
        let prompt_span = Span::styled(self.prompt.clone(), prompt_style);
        let input_span = Span::styled(self.cursor_state.text.clone(), command_style);

        // Combine spans into a line
        let line = Line::from(vec![prompt_span, input_span]);

        // Calculate cursor position (prompt length + cursor position)
        let cursor_position = self.prompt.len() + self.cursor_state.position;

        // Create a paragraph widget with the line
        let paragraph = Paragraph::new(line)
            .style(Style::default())
            .block(Block::default());

        // Render the paragraph
        frame.render_widget(paragraph, area);

        // Set the cursor position
        // Update for ratatui 0.30.0-alpha.2 API change
        frame.set_cursor_position(Some((area.x + cursor_position as u16, area.y)));

        Ok(())
    }

    // Implement as_any and as_any_mut methods
    crate::impl_component_as_any!(CommandPrompt);
}
