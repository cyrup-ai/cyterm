# Cursor Editor

## Overview

The Cursor Editor component provides text manipulation functionality for command input following modern ratatui patterns. It separates state from rendering, uses the Line/Span system for efficient styling, and provides a clean API for input handling with proper event processing.

## API Reference

```rust
/// Stateful text editor with cursor position management
pub struct CursorEditor<'a> {
    /// Text content (using Line for efficient rendering)
    content: Line<'a>,
    /// Default style for text
    style: Style,
    /// Optional block wrapper
    block: Option<Block<'a>>,
    /// Custom cursor symbol
    cursor_symbol: Option<&'a str>,
    /// Display hint
    placeholder: Option<Line<'a>>,
}

/// Editor state with cursor management
pub struct CursorEditorState {
    /// Cursor position in bytes
    cursor_position: usize,
    /// Text content as string
    text: String,
    /// Visual cursor coordinates
    cursor_coords: Option<(u16, u16)>,
}

impl<'a> CursorEditor<'a> {
    /// Create a new cursor editor
    pub fn new() -> Self;
    
    /// Set content to display
    pub fn content(mut self, content: impl Into<Line<'a>>) -> Self;
    
    /// Set text style
    pub fn style(mut self, style: Style) -> Self;
    
    /// Set block wrapper
    pub fn block(mut self, block: Block<'a>) -> Self;
    
    /// Set cursor symbol
    pub fn cursor_symbol(mut self, symbol: &'a str) -> Self;
    
    /// Set placeholder when empty
    pub fn placeholder(mut self, placeholder: impl Into<Line<'a>>) -> Self;
    
    /// Handle input events and update state
    pub fn handle_key_event(&self, key: KeyEvent, state: &mut CursorEditorState) -> bool;
}

impl<'a> StatefulWidget for CursorEditor<'a> {
    type State = CursorEditorState;
    
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State);
}

impl CursorEditorState {
    /// Create a new state
    pub fn new() -> Self;
    
    /// Move cursor left if possible
    pub fn move_left(&mut self);
    
    /// Move cursor right if possible
    pub fn move_right(&mut self);
    
    /// Insert character at current cursor position
    pub fn insert_char(&mut self, c: char);
    
    /// Delete character at current cursor position
    pub fn delete_char(&mut self);
    
    /// Delete character before cursor position
    pub fn backspace(&mut self);
    
    /// Clear all text and reset cursor
    pub fn clear(&mut self);
    
    /// Replace all text and move cursor to end
    pub fn replace_text(&mut self, new_text: &str);
    
    /// Get current text content
    pub fn text(&self) -> &str;
    
    /// Get cursor position
    pub fn cursor_position(&self) -> usize;
}
```

## Implementation Details

The Cursor Editor implements the StatefulWidget pattern with clean separation of state and rendering:

```rust
impl<'a> StatefulWidget for CursorEditor<'a> {
    type State = CursorEditorState;
    
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        // Render block if specified
        let inner_area = match self.block {
            Some(b) => {
                let inner = b.inner(area);
                b.render(area, buf);
                inner
            }
            None => area,
        };
        
        // Prepare content for display
        let text = if state.text.is_empty() && self.placeholder.is_some() {
            // Show placeholder if text is empty
            self.placeholder.unwrap_or_default()
        } else {
            // Create styled text
            self.content.clone().style(self.style)
        };
        
        // Track visual cursor position
        let mut cursor_x = inner_area.x;
        let cursor_y = inner_area.y;
        
        // Render each styled span with cursor tracking
        let mut current_x = inner_area.x;
        let mut byte_idx = 0;

        // Calculate cursor coordinates
        if state.cursor_position > 0 {
            let prefix = &state.text[..state.cursor_position];
            cursor_x += prefix.width() as u16;
        }
        
        // Update cursor position in state
        state.cursor_coords = Some((cursor_x, cursor_y));
        
        // Render text to buffer
        text.render(inner_area, buf);
    }
}

impl CursorEditor {
    pub fn new() -> Self {
        Self {
            position: 0,
            text: String::new(),
        }
    }

    pub fn move_left(&mut self) {
        if self.position > 0 {
            self.position -= 1;
        }
    }

    pub fn move_right(&mut self) {
        if self.position < self.text.len() {
            self.position += 1;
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

    pub fn clear(&mut self) {
        self.text.clear();
        self.position = 0;
    }

    pub fn replace_text(&mut self, new_text: &str) {
        self.text = new_text.to_string();
        self.position = self.text.len();
    }
}
```

## Key Features

1. **Boundary Checking**: All operations include boundary checking to prevent invalid operations
2. **Position Tracking**: Automatically updates cursor position during editing
3. **Simple Interface**: Clean, minimal API for text manipulation
4. **Unified State**: Maintains both text content and cursor position in one structure

## Usage Example

```rust
// Create a cursor editor
let mut editor = CursorEditor::new();

// Handle keyboard input
fn handle_key_event(&mut self, key: KeyEvent) {
    match key.code {
        KeyCode::Char(c) => {
            self.editor.insert_char(c);
        }
        KeyCode::Left => {
            self.editor.move_left();
        }
        KeyCode::Right => {
            self.editor.move_right();
        }
        KeyCode::Backspace => {
            self.editor.backspace();
        }
        KeyCode::Delete => {
            self.editor.delete_char();
        }
        KeyCode::End => {
            // Move to end of line
            self.editor.position = self.editor.text.len();
        }
        KeyCode::Home => {
            // Move to start of line
            self.editor.position = 0;
        }
        KeyCode::Esc => {
            // Clear input
            self.editor.clear();
        }
        _ => {}
    }
}

// Render text with cursor
fn render_editor(&self, frame: &mut Frame, area: Rect) {
    // Create input line with cursor
    let input = &self.editor.text;
    let cursor_pos = self.editor.position;
    
    // Calculate cursor position in terminal coordinates
    let (x, y) = calculate_cursor_position(input, cursor_pos, "$ ");
    
    // Create styled input lines
    let input_lines = create_styled_input_lines(input, "$ ");
    
    // Render input
    frame.render_widget(
        Paragraph::new(input_lines)
            .block(create_command_block(&self.completions)),
        area
    );
    
    // Set cursor
    frame.set_cursor(area.x + x as u16 + 1, area.y + y as u16 + 1);
}
```

## Potential Extensions

While the current implementation provides core functionality, it could be extended with:

1. **Word Movement**: Add methods for moving by word boundaries
2. **Line Navigation**: Support for multi-line text with up/down movement
3. **Selection Support**: Add text selection functionality
4. **Clipboard Integration**: Cut, copy, and paste operations
5. **Undo/Redo Stack**: Track editing history for undo/redo operations

## Integration Points

The Cursor Editor component integrates with:

1. **Command Input**: Manages input text and cursor position
2. **UI Rendering**: Provides cursor position for terminal display
3. **Key Handling**: Processes keyboard input for text editing
4. **Command History**: Works with history navigation to update displayed text

## Performance Considerations

1. **Efficient String Manipulation**: Uses Rust's String methods for text operations
2. **Bounds Checking**: Prevents invalid operations that could cause panics
3. **No Allocations**: Most operations don't require additional allocations
