use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{
    action::Action,
    app::cursor::CursorEditor,
    config::Config,
    ui::{theme::DraculaTheme, util::calculate_cursor_position},
};

pub struct CommandPrompt {
    config: Config,
    action_tx: Option<UnboundedSender<Action>>,
    cursor_editor: CursorEditor,
    prompt: String,
}

impl Default for CommandPrompt {
    fn default() -> Self {
        Self {
            config: Config::default(),
            action_tx: None,
            cursor_editor: CursorEditor::new(),
            prompt: "❯ ".to_string(),
        }
    }
}

impl CommandPrompt {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_input(&self) -> &str {
        &self.cursor_editor.text
    }

    pub fn clear(&mut self) {
        self.cursor_editor.clear();
    }

    pub fn get_cursor_editor(&self) -> &CursorEditor {
        &self.cursor_editor
    }

    pub fn get_cursor_editor_mut(&mut self) -> &mut CursorEditor {
        &mut self.cursor_editor
    }

    /// Create styled input lines with syntax highlighting
    ///
    /// Processes multi-line input, applying the prompt to the first line and
    /// indentation to subsequent lines. Uses shell command syntax highlighting.
    fn create_styled_input_lines(&self, input_str: &str) -> Vec<Line<'static>> {
        let input_lines: Vec<&str> = input_str.split('\n').collect();
        let mut styled_lines = Vec::new();

        // First line gets the prompt
        if let Some(first_line) = input_lines.first() {
            let prompt_span = Span::styled(
                self.prompt.clone(),
                Style::default()
                    .fg(DraculaTheme::CYAN)
                    .add_modifier(Modifier::BOLD),
            );

            let highlighted_command = crate::highlighting::highlight_shell_command(first_line);
            let mut spans = vec![prompt_span];
            for (style, text) in highlighted_command {
                spans.push(Span::styled(text, style));
            }

            styled_lines.push(Line::from(spans));
        } else {
            styled_lines.push(Line::from(vec![Span::styled(
                self.prompt.clone(),
                Style::default()
                    .fg(DraculaTheme::CYAN)
                    .add_modifier(Modifier::BOLD),
            )]));
        }

        // Subsequent lines get indentation matching the prompt width
        let indent = " ".repeat(self.prompt.chars().count());
        for line in input_lines.iter().skip(1) {
            let indent_span =
                Span::styled(indent.clone(), Style::default().fg(DraculaTheme::COMMENT));

            let highlighted_line = crate::highlighting::highlight_shell_command(line);
            let mut spans = vec![indent_span];
            for (style, text) in highlighted_line {
                spans.push(Span::styled(text, style));
            }

            styled_lines.push(Line::from(spans));
        }

        styled_lines
    }

    /// Create command input block with completion hints
    ///
    /// Returns a styled block with rounded borders. If completions are provided,
    /// displays them in the title as a hint to the user.
    fn create_command_block(&self, completions: &[String]) -> Block<'static> {
        use crate::ui::util::rounded_border_set;

        let border_color = Color::Rgb(28, 28, 28);
        let input_bg = DraculaTheme::BACKGROUND;
        let border_set = rounded_border_set();

        let mut block = Block::default()
            .borders(Borders::ALL)
            .border_set(border_set)
            .border_style(
                Style::default()
                    .fg(border_color)
                    .add_modifier(Modifier::DIM),
            )
            .style(Style::default().bg(input_bg));

        if !completions.is_empty() {
            let mut hint_spans = vec![Span::styled(
                "Tab to complete: ",
                Style::default()
                    .fg(DraculaTheme::COMMENT)
                    .add_modifier(Modifier::DIM),
            )];

            hint_spans.push(Span::styled(
                completions[0].clone(),
                Style::default()
                    .fg(DraculaTheme::PURPLE)
                    .add_modifier(Modifier::ITALIC),
            ));

            if completions.len() > 1 {
                hint_spans.push(Span::styled(
                    format!(" (+{} more)", completions.len() - 1),
                    Style::default()
                        .fg(DraculaTheme::COMMENT)
                        .add_modifier(Modifier::DIM),
                ));
            }

            block = block
                .title(Line::from(hint_spans))
                .title_alignment(Alignment::Left);
        }

        block
    }
}

impl Component for CommandPrompt {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> Result<()> {
        self.action_tx = Some(tx);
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
                self.cursor_editor.insert_char(c);
                Ok(None)
            }
            KeyCode::Backspace => {
                self.cursor_editor.backspace();
                Ok(None)
            }
            KeyCode::Delete => {
                self.cursor_editor.delete_char();
                Ok(None)
            }
            KeyCode::Left => {
                self.cursor_editor.move_left();
                Ok(None)
            }
            KeyCode::Right => {
                self.cursor_editor.move_right();
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        match action {
            Action::InsertChar(c) => {
                self.cursor_editor.insert_char(c);
            }
            Action::Backspace => {
                self.cursor_editor.backspace();
            }
            Action::Delete => {
                self.cursor_editor.delete_char();
            }
            Action::CursorLeft => {
                self.cursor_editor.move_left();
            }
            Action::CursorRight => {
                self.cursor_editor.move_right();
            }
            Action::InsertNewline => {
                self.cursor_editor.insert_char('\n');
            }
            Action::Clear => {
                self.cursor_editor.clear();
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        let input_str = &self.cursor_editor.text;
        let input_lines: Vec<&str> = input_str.split('\n').collect();

        let (relative_cursor_line, cursor_col, visible_line_start) =
            calculate_cursor_position(input_str, self.cursor_editor.position);

        let visible_input_lines = if input_lines.is_empty() {
            String::new()
        } else {
            input_lines
                .iter()
                .skip(visible_line_start)
                .take(3) // Show at most 3 lines
                .copied()
                .collect::<Vec<&str>>()
                .join("\n")
        };

        let styled_lines = self.create_styled_input_lines(&visible_input_lines);

        // Use empty completions for now (will be populated by App later if needed)
        let block = self.create_command_block(&[]);

        let input = Paragraph::new(styled_lines)
            .block(block)
            .style(Style::default().bg(DraculaTheme::BACKGROUND));

        frame.render_widget(input, area);

        // Set cursor position
        let x_offset = self.prompt.chars().count() as u16;
        let cursor_x = area.x + cursor_col as u16 + 1 + x_offset;
        let cursor_y = area.y + 1 + relative_cursor_line as u16;

        #[allow(deprecated)]
        frame.set_cursor(cursor_x, cursor_y);

        Ok(())
    }

    crate::impl_component_as_any!(CommandPrompt);
}
