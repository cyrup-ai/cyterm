use color_eyre::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Alignment, Size};
use ratatui::prelude::{Buffer, Color, Modifier, Rect, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::{Frame, symbols};
use std::path::Path;
use syntect::{easy::HighlightLines, highlighting::{ThemeSet, Style as SyntectStyle}, parsing::{SyntaxSet, SyntaxReference}};

use super::Component;
use super::textarea_prompt_style::TextareaPromptStyle;
use crate::action::Action;
use crate::config::Config;
use crate::completion::{BasicCompletionProvider, CompletionProvider, configure_completions};
use crate::types::{CommandHistory, Completions, Cursor};

pub struct TextAreaPrompt {
    pub content: Vec<String>,
    pub cursor: Cursor,
    pub input_mode: InputMode,
    pub messages: Vec<String>,
    pub syntax_set: SyntaxSet,
    pub theme_set: ThemeSet,
    pub command_history: Option<CommandHistory>,
    pub completions: Option<Completions>,
    pub block: Option<Block<'static>>,
    pub focused: bool,
    pub show_line_numbers: bool,
    pub style: Style,
    pub completion_provider: Box<dyn CompletionProvider>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Editing,
    Complete,
}

impl Default for TextAreaPrompt {
    fn default() -> Self {
        Self {
            content: vec![String::new()],
            cursor: Cursor::default(),
            input_mode: InputMode::Normal,
            messages: Vec::new(),
            syntax_set: SyntaxSet::load_defaults_newlines(), 
            theme_set: ThemeSet::load_defaults(),
            command_history: None,
            completions: None,
            block: None,
            focused: false,
            show_line_numbers: false,
            style: Style::default(),
            completion_provider: Box::new(BasicCompletionProvider::default()),
        }
    }
}

impl TextareaPromptStyle for TextAreaPrompt {
    fn get_style(&self) -> Style {
        self.style
    }

    fn set_style(&mut self, style: Style) -> &mut Self {
        self.style = style;
        self
    }

    fn reset_style(&mut self) -> &mut Self {
        self.style = Style::default();
        self
    }
}

impl TextAreaPrompt {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn block(mut self, block: Block<'static>) -> Self {
        self.block = Some(block);
        self
    }

    pub fn with_history(mut self, history: CommandHistory) -> Self {
        self.command_history = Some(history);
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn show_line_numbers(mut self, show: bool) -> Self {
        self.show_line_numbers = show;
        self
    }

    pub fn set_completions(&mut self, completions: Completions) {
        self.completions = Some(completions);
        self.input_mode = InputMode::Complete;
    }

    /// Trigger completions based on the current cursor position
    pub fn trigger_completions(&mut self) {
        if self.content.is_empty() {
            return;
        }
        
        let completions = configure_completions(&self.content, self.cursor.y, self.cursor.x);
        
        if !completions.items.is_empty() {
            self.completions = Some(completions);
            self.input_mode = InputMode::Complete;
        }
    }

    pub fn command_text(&self) -> &str {
        if self.content.is_empty() {
            ""
        } else {
            &self.content[0]
        }
    }

    pub fn clear(&mut self) {
        self.content = vec![String::new()];
        self.cursor.x = 0;
        self.cursor.y = 0;
    }

    pub fn insert_char(&mut self, c: char) {
        if self.content.is_empty() {
            self.content.push(String::new());
        }

        let y = self.cursor.y;
        if y >= self.content.len() {
            self.content.resize(y + 1, String::new());
        }

        let x = self.cursor.x;
        let line = &mut self.content[y];

        // Ensure cursor is at a valid position
        let x = x.min(line.len());

        // Insert the character at cursor position
        if x == line.len() {
            line.push(c);
        } else {
            line.insert(x, c);
        }

        self.cursor.x = x + 1;
    }

    fn get_syntax_for_content(&self) -> Option<&SyntaxReference> {
        // Detect which syntax to use based on content
        // For simplicity, default to a general language when unsure
        if self.content.iter().any(|line| line.contains("fn ") || line.contains("pub ")) {
            self.syntax_set.find_syntax_by_extension("rs")
        } else if self.content.iter().any(|line| line.contains("function") || line.contains("const")) {
            self.syntax_set.find_syntax_by_extension("js")
        } else if self.content.iter().any(|line| line.contains("def ") || line.contains("import ")) {
            self.syntax_set.find_syntax_by_extension("py")
        } else {
            // Default to plaintext if no syntax detected
            self.syntax_set.find_syntax_plain_text()
        }
    }
    
    fn apply_syntax_highlighting(&self, line: &str) -> Vec<(Style, String)> {
        if let Some(syntax_ref) = self.get_syntax_for_content() {
            let theme = &self.theme_set.themes["base16-ocean.dark"];
            let mut highlighter = HighlightLines::new(syntax_ref, theme);
            
            // Apply highlighting
            match highlighter.highlight_line(line, &self.syntax_set) {
                Ok(ranges) => ranges
                    .into_iter()
                    .map(|(style, text)| {
                        let color = style.foreground;
                        (
                            Style::default().fg(Color::Rgb(color.r, color.g, color.b)),
                            text.to_string(),
                        )
                    })
                    .collect(),
                Err(_) => vec![(self.get_style(), line.to_string())],
            }
        } else {
            // If no syntax highlighting is available, return the default style
            vec![(self.get_style(), line.to_string())]
        }
    }

    pub fn delete_char(&mut self) {
        if self.content.is_empty() {
            return;
        }

        let y = self.cursor.y;
        if y >= self.content.len() {
            return;
        }

        let x = self.cursor.x;
        let line = &mut self.content[y];

        if x > 0 && !line.is_empty() {
            // Delete the character at cursor position - 1
            if x <= line.len() {
                line.remove(x - 1);
                self.cursor.x = x - 1;
            }
        } else if y > 0 {
            // At beginning of line, join with previous line
            let current_line = self.content.remove(y);
            let prev_line = &mut self.content[y - 1];
            self.cursor.x = prev_line.len();
            prev_line.push_str(&current_line);
            self.cursor.y = y - 1;
        }
    }

    pub fn move_cursor_left(&mut self) {
        if self.cursor.x > 0 {
            self.cursor.x -= 1;
        } else if self.cursor.y > 0 {
            // Move to end of previous line
            self.cursor.y -= 1;
            self.cursor.x = self.content[self.cursor.y].len();
        }
    }

    pub fn move_cursor_right(&mut self) {
        if self.content.is_empty() {
            return;
        }

        let y = self.cursor.y;
        if y >= self.content.len() {
            return;
        }

        let line = &self.content[y];
        if self.cursor.x < line.len() {
            self.cursor.x += 1;
        } else if y < self.content.len() - 1 {
            // Move to beginning of next line
            self.cursor.y += 1;
            self.cursor.x = 0;
        }
    }

    pub fn move_cursor_up(&mut self) {
        if self.cursor.y > 0 {
            self.cursor.y -= 1;
            let line_length = self.content[self.cursor.y].len();
            self.cursor.x = self.cursor.x.min(line_length);
        }
    }

    pub fn move_cursor_down(&mut self) {
        if !self.content.is_empty() && self.cursor.y < self.content.len() - 1 {
            self.cursor.y += 1;
            let line_length = self.content[self.cursor.y].len();
            self.cursor.x = self.cursor.x.min(line_length);
        }
    }

    pub fn move_cursor_to_start_of_line(&mut self) {
        self.cursor.x = 0;
    }

    pub fn move_cursor_to_end_of_line(&mut self) {
        if !self.content.is_empty() && self.cursor.y < self.content.len() {
            self.cursor.x = self.content[self.cursor.y].len();
        }
    }
}

impl Widget for &TextAreaPrompt {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // First render the block if present
        let inner_area = if let Some(block) = &self.block {
            let inner = block.inner(area);
            block.clone().render(area, buf);
            inner
        } else {
            area
        };

        // Then render the text content with line numbers if needed
        if !self.content.is_empty() {
            let block_space = if self.block.is_some() { 1 } else { 0 };
            let inner_height = area.height.saturating_sub(2 * block_space) as usize;
            let inner_width = area.width.saturating_sub(2 * block_space) as usize;

            // Calculate line number width if showing line numbers
            let line_number_width = if self.show_line_numbers {
                // Width needed for the largest line number + 1 space
                (self.content.len().to_string().len() + 1) as u16
            } else {
                0
            };

            // Available width for text content
            let content_width = area
                .width
                .saturating_sub(2 * block_space + line_number_width);

            // Simple implementation - no scrolling
            let start_y = 0.min(self.content.len().saturating_sub(inner_height));
            let end_y = (start_y + inner_height).min(self.content.len());

            for (i, line_idx) in (start_y..end_y).enumerate() {
                // Calculate y position within buffer
                let y = inner_area.y + i as u16;

                // Render line number if enabled
                if self.show_line_numbers {
                    let line_number = (line_idx + 1).to_string();
                    let line_number_style = Style::default().fg(Color::DarkGray);
                    let padding = line_number_width - line_number.len() as u16 - 1;

                    for j in 0..padding {
                        buf.set_string(inner_area.x + j, y, " ", line_number_style);
                    }

                    buf.set_string(
                        inner_area.x + padding,
                        y,
                        format!("{} ", line_number),
                        line_number_style,
                    );
                }

                // Render line content
                let line = &self.content[line_idx];
                let content_x = inner_area.x + line_number_width;

                // Basic rendering - no syntax highlighting
                let visible_line = if line.len() > inner_width {
                    &line[0..inner_width]
                } else {
                    line
                };

                // Apply syntax highlighting to the line
                let highlighted = self.apply_syntax_highlighting(visible_line);
                
                // Render the highlighted line
                let mut x_offset = 0;
                for (style, text) in highlighted {
                    buf.set_string(content_x + x_offset, y, text.as_str(), style);
                    x_offset += text.len() as u16;
                }
            }
        }
        
        // Render completions if they exist
        if let Some(completions) = &self.completions {
            if !completions.items.is_empty() && self.input_mode == InputMode::Complete {
                let block_space = if self.block.is_some() { 1 } else { 0 };
                let start_y = area.height.saturating_sub(completions.items.len() as u16 + 2 + block_space);
                
                // Draw completions container
                let completion_area = Rect {
                    x: area.x + block_space,
                    y: area.y + start_y,
                    width: area.width.saturating_sub(2 * block_space),
                    height: (completions.items.len() as u16 + 2).min(area.height.saturating_sub(start_y)),
                };
                
                // Draw completion box
                let completion_block = Block::default()
                    .borders(Borders::ALL)
                    .title(Span::styled("Completions", Style::default().fg(Color::Cyan)));
                completion_block.render(completion_area, buf);
                
                // Draw completion items
                let inner_area = completion_block.inner(completion_area);
                for (i, item) in completions.items.iter().enumerate() {
                    let y = inner_area.y + i as u16;
                    if y < inner_area.y + inner_area.height {
                        let style = if i == completions.selected {
                            Style::default().fg(Color::Black).bg(Color::Cyan)
                        } else {
                            Style::default()
                        };
                        
                        let prefix = if i == completions.selected { "> " } else { "  " };
                        buf.set_string(inner_area.x, y, format!("{}{}", prefix, item), style);
                    }
                }
            }
        }

        // Finally render the cursor
        if self.focused && !self.content.is_empty() {
            let block_space = if self.block.is_some() { 1 } else { 0 };

            // Add space for line numbers if shown
            let line_number_width = if self.show_line_numbers {
                (self.content.len().to_string().len() + 1) as u16
            } else {
                0
            };

            let cursor_x = self.cursor.x.min(if self.cursor.y < self.content.len() {
                self.content[self.cursor.y].len()
            } else {
                0
            });

            // Simple implementation - no scrolling
            let x = inner_area.x + line_number_width + cursor_x as u16;
            let y = inner_area.y + self.cursor.y as u16;

            // Only render if cursor is within visible area
            if x < area.x + area.width
                && y < area.y + area.height
                && x < buf.area().width
                && y < buf.area().height
            {
                if let Some(cell) = buf.get_mut(x, y) {
                    // Choose background color based on input mode
                    let bg_color = match self.input_mode {
                        InputMode::Normal => Color::DarkGray,
                        InputMode::Editing => Color::Yellow,
                        InputMode::Complete => Color::Cyan,
                    };

                    cell.set_style(Style::default().bg(bg_color));
                }
            }
        }
    }
}

impl Component for TextAreaPrompt {
    fn register_config_handler(&mut self, _config: Config) -> Result<()> {
        // Store config settings if needed
        Ok(())
    }

    fn init(&mut self, _area: Size) -> Result<()> {
        Ok(())
    }

    fn handle_key_event(&mut self, key: KeyEvent) -> Result<Option<Action>> {
        match self.input_mode {
            InputMode::Normal | InputMode::Editing => {
                match (key.code, key.modifiers) {
                    // Basic cursor movement
                    (KeyCode::Left, _) => self.move_cursor_left(),
                    (KeyCode::Right, _) => self.move_cursor_right(),
                    (KeyCode::Up, _) => self.move_cursor_up(),
                    (KeyCode::Down, _) => self.move_cursor_down(),
                    (KeyCode::Home, _) => self.move_cursor_to_start_of_line(),
                    (KeyCode::End, _) => self.move_cursor_to_end_of_line(),

                    // Text editing
                    (KeyCode::Char(c), _) => self.insert_char(c),
                    (KeyCode::Backspace, _) => self.delete_char(),
                    (KeyCode::Enter, _) => {
                        // Single line mode - treat as submission
                        return Ok(Some(Action::ExecuteCommand));
                    }
                    (KeyCode::Esc, _) => {
                        self.input_mode = InputMode::Normal;
                    }
                    (KeyCode::Tab, _) => {
                        // Trigger completions on tab press
                        self.trigger_completions();
                    }
                    _ => {}
                }
            }
            InputMode::Complete => match (key.code, key.modifiers) {
                (KeyCode::Esc, _) => {
                    self.completions = None;
                    self.input_mode = InputMode::Editing;
                },
                (KeyCode::Up, _) => {
                    if let Some(completions) = &mut self.completions {
                        if completions.selected > 0 {
                            completions.selected -= 1;
                        } else if !completions.items.is_empty() {
                            completions.selected = completions.items.len() - 1;
                        }
                    }
                },
                (KeyCode::Down, _) => {
                    if let Some(completions) = &mut self.completions {
                        if !completions.items.is_empty() {
                            completions.selected = (completions.selected + 1) % completions.items.len();
                        }
                    }
                },
                (KeyCode::Enter, _) => {
                    // Apply the selected completion
                    if let Some(completions) = &self.completions {
                        if !completions.items.is_empty() {
                            let selected_completion = &completions.items[completions.selected];
                            
                            // Clear current line and insert completion
                            if !self.content.is_empty() {
                                self.content[self.cursor.y] = selected_completion.clone();
                                self.cursor.x = selected_completion.len();
                            }
                            
                            // Exit completion mode
                            self.completions = None;
                            self.input_mode = InputMode::Editing;
                        }
                    }
                }
                _ => {}
            },
        }

        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Render the text area - use a reference since Widget is implemented for &TextAreaPrompt
        let widget_ref = &*self;
        frame.render_widget(widget_ref, area);

        Ok(())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
