# TextareaPrompt Component

This document details the implementation of a TextareaPrompt component compatible with ratatui v0.30.0-alpha.2. The component provides a multi-line text input with advanced syntax highlighting, command history navigation, tab completion, and slash command support.

## Table of Contents

1. [Architecture](#architecture)
2. [API Reference](#api-reference)
3. [Implementation Details](#implementation-details)
4. [Usage Examples](#usage-examples)
5. [Syntax Highlighting](#syntax-highlighting)
6. [Special Commands](#special-commands)
7. [Customization](#customization)
8. [Compatibility Notes](#compatibility-notes)

## Architecture

The TextareaPrompt component is built to work with ratatui v0.30's new architecture, which splits functionality across multiple crates:

```ascii
┌───────────────────┐     ┌────────────────────┐
│   ratatui-core    │←────│  ratatui-widgets   │
└───────────────────┘     └────────────────────┘
         ↑                          ↑
         │                          │
┌───────────────────┐     ┌────────────────────┐
│  Backend Adapter  │     │  TextareaPrompt    │
│  (e.g. crossterm) │     │     Component      │
└───────────────────┘     └────────────────────┘
```

### Component Structure

The TextareaPrompt follows both the Widget and StatefulWidget patterns used in ratatui v0.30:

- **State**: Maintains cursor position, command history, and input buffer
- **Widget**: Renders the input area, syntax highlighting, and completion suggestions
- **Handlers**: Process keyboard events for text editing, history navigation, and special commands

### Key Features

- Multi-line text editing with advanced syntax highlighting for shell commands
- Precise cursor positioning with line tracking for multi-line editing
- Command history navigation (up/down arrows)
- Tab completion with filesystem path support and visual hints
- Special command processing (slash and colon commands like `/help`, `:q`)
- Line wrapping and proper indentation for continuation lines
- Dracula theme-based styling with customization options
- Fluent Stylize-like API for easy styling and customization
- Builder pattern and mutable methods for flexible usage
- Rounded border styling for better aesthetics

## API Reference

### Creating a TextareaPrompt

```rust
use ratatui::prelude::*;
use crate::components::TextareaPrompt;

// Create with default settings
let mut textarea = TextareaPrompt::default();

// Create with builder pattern
let mut textarea = TextareaPrompt::new()
    .prompt("> ")                      // Custom prompt string
    .placeholder("Type a command...")  // Placeholder text
    .max_history(1000)                 // Maximum history items
    .with_syntect(true);               // Enable syntect-based highlighting

// Style with explicit Style object
let mut textarea = TextareaPrompt::new()
    .style(Style::default().fg(Color::Green));

// Style with fluent Stylize-like interface
let mut textarea = TextareaPrompt::new()
    .fg(Color::Red)                    // Set foreground color
    .bg(Color::Black)                  // Set background color
    .bold()                            // Make text bold
    .italic()                          // Make text italic
    .underlined();                     // Add underline

// Combine styling with other configuration
let mut textarea = TextareaPrompt::new()
    .prompt("$ ")
    .fg(DraculaTheme::PURPLE)
    .bold()
    .dim();
```

### Core Methods

```rust
// Get the current command text
pub fn command_text(&self) -> String;

// Set the input text and update cursor state
pub fn set_input(&mut self, text: String) -> &mut Self;

// Clear the current input
pub fn clear(&mut self) -> &mut Self;

// Execute the current command (returns command, special command)
pub fn execute_command(&mut self) -> Option<(String, Option<SpecialCommand>)>;

// Process special slash commands
pub fn process_special_command(&self) -> Option<SpecialCommand>;

// Auto-generate completions
pub fn get_completions(&self) -> Vec<String>;

// Set available completions for tab completion
pub fn set_completions(&mut self, completions: Vec<String>) -> &mut Self;

// Load command history from disk
pub fn load_history(&mut self) -> Result<()>;

// Save command history to disk
pub fn save_history(&mut self) -> Result<()>;
```

### Styling Methods

```rust
// Get current style
pub fn get_style(&self) -> Style;

// Builder pattern methods (for fluent creation)
pub fn style(self, style: Style) -> Self;
pub fn fg(self, color: Color) -> Self;
pub fn bg(self, color: Color) -> Self;
pub fn add_modifier(self, modifier: Modifier) -> Self;
pub fn bold(self) -> Self;
pub fn italic(self) -> Self;
pub fn underlined(self) -> Self;
pub fn dim(self) -> Self;
pub fn crossed_out(self) -> Self;

// Mutable reference methods (for existing instances)
pub fn set_style(&mut self, style: Style) -> &mut Self;
pub fn set_fg(&mut self, color: Color) -> &mut Self;
pub fn set_bg(&mut self, color: Color) -> &mut Self;
pub fn set_modifier(&mut self, modifier: Modifier) -> &mut Self;
pub fn set_bold(&mut self) -> &mut Self;
pub fn set_italic(&mut self) -> &mut Self;
pub fn set_underlined(&mut self) -> &mut Self;
pub fn set_dim(&mut self) -> &mut Self;
pub fn set_crossed_out(&mut self) -> &mut Self;
```

### Cursor Management

```rust
// Get current cursor position
pub fn cursor_position(&self) -> usize;

// Get position of cursor within current line
pub fn get_line_cursor_position(&self) -> usize;

// Get the current line of text
pub fn get_current_line(&self) -> &str;

// Calculate cursor coordinates (x, y) from position
pub fn cursor_coords(&self) -> (usize, usize);

// Adjust cursor position when changing lines
pub fn adjust_cursor_position_for_line(&mut self);
```

### Event Handling

```rust
// Handle keyboard input events with action dispatching
pub fn handle_key_event(&mut self, key: KeyEvent) -> Result<Option<Action>>;

// Handle specific key events for text editing
fn handle_key(&mut self, key: KeyEvent);

// History navigation
fn history_previous(&mut self) -> &mut Self;
fn history_next(&mut self) -> &mut Self;
```

### Rendering

```rust
// Render the textarea as a widget (by value)
impl Widget for TextareaPrompt {
    fn render(self, area: Rect, buf: &mut Buffer);
}

// Render the textarea as a widget (by reference)
impl<'a> Widget for &'a TextareaPrompt {
    fn render(self, area: Rect, buf: &mut Buffer);
}

// Render as a stateful widget
impl StatefulWidget for TextareaPrompt {
    type State = TextareaState;
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State);
}

// Component integration
impl Component for TextareaPrompt {
    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()>;
    fn handle_key_event(&mut self, key: KeyEvent) -> Result<Option<Action>>;
    fn update(&mut self, action: Action) -> Result<Option<Action>>;
}
```

## Implementation Details

### State Management

The TextareaPrompt maintains comprehensive state variables:

```rust
pub struct TextareaPrompt {
    // Input and cursor state
    input: String,
    cursor_position: usize,
    cursor_line: usize,
    scroll_offset: usize,
    is_multiline: bool,
    
    // History state
    history: CommandHistory,
    history_position: Option<usize>,
    history_search_mode: bool,
    
    // UI state
    prompt: String,
    placeholder: String,
    completions: Vec<String>,
    syntax_highlight_enabled: bool,
    
    // Style configuration
    custom_style: Option<Style>,
    
    // Application integration
    command_tx: Option<UnboundedSender<Action>>,
    config: Config,
}
```

### Text Rendering with Advanced Syntax Highlighting

The component uses a sophisticated implementation of syntax highlighting for shell commands that handles quoted strings, variables, keywords, and command detection:

```rust
/// Highlight a shell command with smart syntax highlighting
fn highlight_shell_command(cmd: &str) -> Vec<(Style, String)> {
    // State tracking for quotes and command recognition
    let mut in_single_quotes = false;
    let mut in_double_quotes = false;
    let mut current_word_start = None;
    let mut words = Vec::new();
    
    // First pass: identify words and quoted regions
    for (i, c) in cmd.char_indices() {
        // Handle escape sequences, quotes, and word boundaries
        // Sophisticated logic to correctly handle shell syntax
    }
    
    // Second pass: apply appropriate styling based on word context
    // Different styles for commands, options, variables, strings, etc.
}
```

Additionally, the component can leverage the Syntect library for more advanced highlighting:

```rust
fn highlight_with_syntect(text: &str, syntax_name: &str) -> Option<Vec<(Style, String)>> {
    // Find syntax definition
    let syntax = get_syntax_set().find_syntax_by_name(syntax_name)?;
    let theme = get_theme_set().themes.get("Dracula")?;
    
    // Create highlighter and process text
    let mut h = HighlightLines::new(syntax, theme);
    let highlighted = h.highlight_line(text, get_syntax_set());
    
    // Convert syntect styles to ratatui styles
    // ...
}
```

### Multi-line Input Handling

The component handles multi-line input with precise cursor positioning:

```rust
// Handle newline insertion with Shift+Enter
fn handle_newline(&mut self) {
    let current_position = self.cursor_position;
    self.input.insert(current_position, '\n');
    self.cursor_position += 1;
    self.cursor_line += 1;
    self.is_multiline = true;
}

// Calculate cursor line based on absolute position
fn calculate_cursor_line(&mut self) {
    if !self.is_multiline {
        self.cursor_line = 0;
        return;
    }
    
    let mut line = 0;
    let mut pos = 0;
    
    for c in self.input.chars() {
        if pos == self.cursor_position {
            break;
        }
        if c == '\n' {
            line += 1;
        }
        pos += 1;
    }
    
    self.cursor_line = line;
}

// Adjust cursor when moving between lines of different lengths
fn adjust_cursor_position_for_line(&mut self) {
    let line_start = self.get_line_start_position();
    let current_line = self.get_current_line();
    let line_cursor = self.get_line_cursor_position();
    
    // Make sure the cursor isn't beyond the end of the line
    let line_length = current_line.len();
    let new_line_cursor = line_cursor.min(line_length);
    
    // Set the absolute cursor position
    self.cursor_position = line_start + new_line_cursor;
}
```

### Special Command Processing

The component supports slash and colon commands for system operations:

```rust
pub fn process_special_command(&self) -> Option<SpecialCommand> {
    let command = self.input.trim();
    match command {
        "/jobs" | ":j" => Some(SpecialCommand::SwitchView { tab: 0, unified: false }),
        "/logs" | ":l" => Some(SpecialCommand::SwitchView { tab: 1, unified: false }),
        "/repl" | ":r" => Some(SpecialCommand::SwitchView { tab: 0, unified: true }),
        "/help" | ":h" => {
            let help_text = "\
CyRun Help:
-----------
/jobs or :j  - Switch to jobs view (tab mode)
/logs or :l  - Switch to logs view (tab mode)
/repl or :r  - Switch to REPL view (scrolling history)
/help or :h  - Show this help message
/clear or :c - Clear command history
/quit or :q  - Exit application
...";
            Some(SpecialCommand::Help(help_text.to_string()))
        },
        "/clear" | ":c" => Some(SpecialCommand::ClearHistory),
        "/quit" | ":q" => Some(SpecialCommand::Quit),
        _ => None,
    }
}
```

### File Path Completion

Advanced tab completion that supports filesystem paths:

```rust
pub fn get_completions(&self) -> Vec<String> {
    let input = self.input.trim();
    
    // Handle slash commands
    if input.starts_with('/') || input.starts_with(':') {
        // Return matching command completions
        ...
    }
    
    // For shell commands, try to complete file paths
    if !input.is_empty() {
        let words: Vec<&str> = input.split_whitespace().collect();
        
        // Only try to complete the last word
        if let Some(last_word) = words.last() {
            // Extract base directory and filename prefix
            let base_dir = ...;
            let file_prefix = ...;
            
            // Read directory entries and find matches
            if let Ok(entries) = std::fs::read_dir(&base_dir) {
                for entry in entries.filter_map(Result::ok) {
                    if let Some(name) = entry.file_name().to_str() {
                        if name.starts_with(&file_prefix) {
                            // Add trailing slash for directories
                            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                                completions.push(format!("{}/", path));
                            } else {
                                completions.push(path);
                            }
                        }
                    }
                }
            }
        }
    }
    
    // Return the completions
    ...
}
```

## Usage Examples

### Basic Integration

```rust
use ratatui::prelude::*;
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use crate::components::TextareaPrompt;

fn main() -> Result<()> {
    // Terminal setup
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let mut textarea = TextareaPrompt::default();
    
    loop {
        terminal.draw(|f| {
            let size = f.size();
            let input_area = Rect::new(0, size.height - 5, size.width, 5);
            textarea.draw(f, input_area).unwrap();
        })?;
        
        if let Event::Key(key) = event::read()? {
            if key.code == KeyCode::Char('c') && key.modifiers == KeyModifiers::CONTROL {
                break;
            }
            
            if let Ok(Some(action)) = textarea.handle_key_event(key) {
                match action {
                    // Handle command execution
                    Action::RunCommand(cmd) => println!("Executing: {}", cmd),
                    // Handle view switching
                    Action::SwitchView { tab, unified } => switch_view(tab, unified),
                    // Handle quit action
                    Action::Quit => break,
                    // Handle other actions
                    _ => {}
                }
            }
        }
    }
    
    Ok(())
}
```

### With Special Commands

```rust
// Process a special command directly
match textarea.process_special_command() {
    Some(SpecialCommand::Help(text)) => {
        // Display help text
        show_help_dialog(text);
    },
    Some(SpecialCommand::ClearHistory) => {
        // Clear history
        clear_command_history();
    },
    Some(SpecialCommand::Quit) => {
        // Exit application
        break;
    },
    Some(SpecialCommand::SwitchView { tab, unified }) => {
        // Switch to different view
        switch_view(tab, unified);
    },
    None => {
        // Not a special command, execute as normal
        execute_command(cmd);
    }
}
```

## Special Commands

The TextareaPrompt component supports several special commands for system control:

| Command | Alternative | Description |
|---------|-------------|-------------|
| `/jobs` | `:j` | Switch to jobs view (tab mode) |
| `/logs` | `:l` | Switch to logs view (tab mode) |
| `/repl` | `:r` | Switch to REPL view |
| `/help` | `:h` | Display help information |
| `/clear` | `:c` | Clear command history |
| `/quit` | `:q` | Exit the application |

These commands are processed before normal command execution and return a `SpecialCommand` enum that the application can handle appropriately.

## Syntax Highlighting

The TextareaPrompt uses an advanced syntax highlighting system that recognizes shell command syntax patterns:

### Shell Command Highlighting

```rust
// Define syntax elements to highlight
let keywords = [
    "if", "then", "else", "elif", "fi", "case", "esac", "for", "select", 
    "while", "until", "do", "done", "in", "function", "time", "coproc"
];

let commands = [
    "cd", "ls", "grep", "find", "sed", "awk", "cat", "echo", "mkdir", 
    "rm", "cp", "mv", "chmod", "chown", "sudo", "apt", "brew", "yum", 
    "git", "docker", "curl", "wget", "ssh", "touch", "export", "source"
];

// Apply contextual highlighting
let style = if is_command_position {
    Style::default().fg(DraculaTheme::CYAN).add_modifier(Modifier::BOLD)
} else if is_keyword {
    Style::default().fg(DraculaTheme::PURPLE).add_modifier(Modifier::BOLD)
} else if is_variable {
    Style::default().fg(DraculaTheme::YELLOW)
} else if is_option {
    Style::default().fg(DraculaTheme::CYAN)
} else if is_quoted {
    Style::default().fg(DraculaTheme::YELLOW)
} else {
    Style::default().fg(DraculaTheme::FOREGROUND)
};
```

### SyntectHighlighting Integration

For more accurate highlighting, the component can use the syntect library:

```rust
fn highlight_with_syntect(text: &str, syntax_name: &str) -> Option<Vec<(Style, String)>> {
    // Try to find a syntax definition
    let syntax = get_syntax_set().find_syntax_by_name(syntax_name)?;
    let theme = get_theme_set().themes.get("Dracula")?;
    
    // Create a syntax highlighter
    let mut h = HighlightLines::new(syntax, theme);
    let highlighted = h.highlight_line(text, get_syntax_set());
    
    // Convert syntect styles to ratatui styles
    if let Ok(highlighted) = highlighted {
        let result = highlighted.iter().map(|(style, text)| {
            // Extract foreground color
            let fg = convert_syntect_color(style);
            // Create ratatui style with appropriate modifiers
            let mut ratatui_style = Style::default().fg(fg);
            // Add modifiers (bold, italic, etc.)
            // ...
            (ratatui_style, text.to_string())
        }).collect();
        
        Some(result)
    } else {
        None
    }
}
```

## Customization

### Styling

The TextareaPrompt component uses ratatui's styling system with the Dracula theme:

```rust
// Dracula theme implementation
pub struct DraculaTheme;

impl DraculaTheme {
    // Main Dracula colors
    pub const BACKGROUND: Color = Color::Rgb(40, 42, 54);
    pub const CURRENT_LINE: Color = Color::Rgb(68, 71, 90);
    pub const FOREGROUND: Color = Color::Rgb(248, 248, 242);
    pub const COMMENT: Color = Color::Rgb(98, 114, 164);
    pub const CYAN: Color = Color::Rgb(139, 233, 253);
    pub const GREEN: Color = Color::Rgb(80, 250, 123);
    pub const ORANGE: Color = Color::Rgb(255, 184, 108);
    pub const PINK: Color = Color::Rgb(255, 121, 198);
    pub const PURPLE: Color = Color::Rgb(189, 147, 249);
    pub const RED: Color = Color::Rgb(255, 85, 85);
    pub const YELLOW: Color = Color::Rgb(241, 250, 140);
}
```

### Rounded Borders

The component uses rounded borders for better aesthetics:

```rust
fn rounded_border_set() -> ratatui::widgets::BorderSet {
    ratatui::widgets::BorderSet {
        top_left: "╭".into(),
        top_right: "╮".into(),
        bottom_left: "╰".into(),
        bottom_right: "╯".into(),
        horizontal: "─".into(),
        vertical: "│".into(),
    }
}

fn create_command_block(completions: &[String]) -> Block<'static> {
    // ...
    let border_set = rounded_border_set();
    
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_set(border_set)
        .border_style(Style::default().fg(border_color).add_modifier(Modifier::DIM))
        .style(Style::default().bg(input_bg));
    // ...
}
```

### Builder Pattern

The component supports a builder pattern for easy customization:

```rust
impl TextareaPrompt {
    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = prompt.into();
        self
    }
    
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }
    
    pub fn max_history(mut self, max: usize) -> Self {
        self.history = CommandHistory::new(max);
        self
    }
    
    pub fn with_syntect(mut self, enabled: bool) -> Self {
        self.syntax_highlight_enabled = enabled;
        self
    }
    
    pub fn style(mut self, style: Style) -> Self {
        self.custom_style = Some(style);
        self
    }
    
    // New styling methods
    pub fn fg(mut self, color: Color) -> Self {
        let style = self.current_style().fg(color);
        self.custom_style = Some(style);
        self
    }
    
    pub fn bg(mut self, color: Color) -> Self {
        let style = self.current_style().bg(color);
        self.custom_style = Some(style);
        self
    }
    
    pub fn bold(self) -> Self {
        self.add_modifier(Modifier::BOLD)
    }
    
    pub fn italic(self) -> Self {
        self.add_modifier(Modifier::ITALIC)
    }
    
    // ... and more style modifiers
}
```

### Styling Examples

```rust
// Builder pattern: Basic styling with foreground and background
let textarea = TextareaPrompt::new()
    .fg(Color::Yellow)
    .bg(Color::Black);

// Builder pattern: Advanced styling with modifiers
let textarea = TextareaPrompt::new()
    .fg(DraculaTheme::PURPLE)
    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    
// Builder pattern: Combining functional and styling configuration
let textarea = TextareaPrompt::new()
    .prompt(">> ")
    .placeholder("Enter command...")
    .with_syntect(true)
    .fg(DraculaTheme::GREEN)
    .bold()
    .italic();

// Mutable methods: Updating existing instance style
let mut textarea = TextareaPrompt::default();
textarea.set_fg(DraculaTheme::CYAN)
        .set_bg(DraculaTheme::BACKGROUND)
        .set_bold()
        .set_underlined();

// Mutable methods: Conditional styling
let mut textarea = TextareaPrompt::default();
if is_error {
    textarea.set_fg(DraculaTheme::RED).set_bold();
} else if is_warning {
    textarea.set_fg(DraculaTheme::ORANGE).set_italic();
} else {
    textarea.set_fg(DraculaTheme::GREEN);
}
```
```

## Compatibility Notes

### Migration from tui-textarea

This implementation replaces the dependency on `tui-textarea` v0.7.0, which is not compatible with ratatui v0.30.0-alpha.2. Key improvements:

1. **Advanced Syntax Highlighting**: More sophisticated syntax highlighting with context-aware styling.

2. **Precise Cursor Management**: Better handling of cursor positions in multi-line text with proper line tracking.

3. **Component Architecture**: Clean separation between state and rendering using both Widget and StatefulWidget patterns.

4. **Special Command Support**: Built-in support for slash and colon commands for system operations.

5. **Path Completion**: Intelligent file path completion with directory detection.

6. **Proper Styling**: Integrated with the Dracula theme with rounded borders for better aesthetics.

7. **Tab Completion**: Visual tab completion hints with sophisticated styling.

8. **Fluent Styling API**: A Stylize-like interface with method chaining for easy styling:
   ```rust
   // Before (with tui-textarea)
   let textarea = TextArea::new(vec![String::new()]);
   textarea.set_style(Style::default().fg(Color::Green));
   
   // Now (with TextareaPrompt)
   let textarea = TextareaPrompt::new()
       .fg(Color::Green)
       .bold()
       .underlined();
   ```

### Compatibility with ratatui v0.30

This component is designed specifically for the ratatui v0.30 architecture:

- Uses ratatui-core types for core functionality (Rect, Style, etc.)
- Compatible with the new widget system
- Implements both Widget and StatefulWidget traits
- Uses the new rendering approach with proper buffer manipulation
- Supports the split backend architecture

When upgrading from previous versions, ensure you're using the appropriate imports:

```rust
// For ratatui v0.30
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::text::{Line, Span};

// Instead of
// use ratatui::style::{Style, Color};
// use ratatui::layout::Rect;
// etc.
```

### Future Compatibility

As ratatui v0.30 is still in alpha, some APIs may change before the final release. The TextareaPrompt component is designed to be adaptable to these changes, with most functionality isolated in self-contained methods that can be updated independently.