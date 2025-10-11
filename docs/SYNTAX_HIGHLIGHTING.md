# Syntax Highlighting Component

This document describes the implementation of syntax highlighting for terminal applications using ratatui v0.30.0-alpha.2, compatible with the TextareaPrompt component.

## Table of Contents

1. [Overview](#overview)
2. [API Reference](#api-reference)
3. [Implementation Details](#implementation-details)
4. [Integration Examples](#integration-examples)
5. [Performance Considerations](#performance-considerations)
6. [Compatibility Notes](#compatibility-notes)

## Overview

The syntax highlighting component provides real-time, performant highlighting for shell commands and other text in terminal applications. It leverages ratatui v0.30's new styling capabilities while maintaining high performance through efficient caching.

```ascii
┌─────────────────────┐     ┌─────────────────────┐
│  SyntaxHighlighter  │────▶│   TextareaPrompt    │
└─────────────────────┘     └─────────────────────┘
          │                           │
          ▼                           ▼
┌─────────────────────┐     ┌─────────────────────┐
│   SyntaxRegistry    │     │    TerminalOutput   │
└─────────────────────┘     └─────────────────────┘
```

### Key Features

- Modern interface returning `Text<'static>` with fully styled spans
- Fast, incremental syntax highlighting for shell commands and many languages
- Seamless integration with ratatui's Line/Span system
- Theme-aware highlighting that follows your terminal theme
- Memory-efficient implementation with minimal allocations
- Thread-safe with proper "Hidden Box/Pin" pattern for async operations

## API Reference

### Core Highlighting Functions

```rust
/// Highlight a shell command with syntax highlighting using Line/Span system
pub fn highlight_shell_command(cmd: &str) -> Text<'static>;

/// Highlight text with auto language detection
pub fn highlight_text(
    text: &str, 
    language_hint: Option<&str>
) -> Text<'static>;

/// Convert syntect theme to ratatui styles
pub fn convert_syntect_theme_to_styles(theme: &SyntaxTheme) -> HashMap<&'static str, Style>;

/// Set custom theme for syntax highlighting
pub fn set_highlighting_theme(theme: HighlightTheme) -> Result<(), HighlightError>;

/// Get syntax set with bundled syntaxes
fn get_syntax_set() -> &'static SyntaxSet;

/// Get theme set with bundled themes
fn get_theme_set() -> &'static ThemeSet;
```

### Theme Integration

```rust
/// Define a Dracula theme for consistent styling
struct DraculaTheme;

impl DraculaTheme {
    // Main Dracula colors
    const BACKGROUND: Color = Color::Rgb(40, 42, 54);
    const CURRENT_LINE: Color = Color::Rgb(68, 71, 90);
    const FOREGROUND: Color = Color::Rgb(248, 248, 242);
    const COMMENT: Color = Color::Rgb(98, 114, 164);
    const CYAN: Color = Color::Rgb(139, 233, 253);
    const GREEN: Color = Color::Rgb(80, 250, 123);
    const ORANGE: Color = Color::Rgb(255, 184, 108);
    const PINK: Color = Color::Rgb(255, 121, 198);
    const PURPLE: Color = Color::Rgb(189, 147, 249);
    const RED: Color = Color::Rgb(255, 85, 85);
    const YELLOW: Color = Color::Rgb(241, 250, 140);
}
```

### Advanced Configuration

```rust
/// Configure syntax highlighting options
pub struct SyntaxHighlightConfig {
    /// Whether to use cached syntax definitions
    pub use_cache: bool,
    /// Maximum line length to highlight (for performance)
    pub max_line_length: Option<usize>,
    /// Custom theme to use (or None for default)
    pub theme: Option<String>,
}

/// Initialize the syntax highlighting system
pub fn init_syntax_highlighting(config: SyntaxHighlightConfig);
```

## Implementation Details

### Efficient Syntax Highlighting

The component uses a lightweight approach to syntax highlighting:

```rust
pub fn highlight_shell_command(cmd: &str) -> Vec<(Style, String)> {
    let mut result = Vec::new();
    
    // Simple tokens to highlight - keywords and features of shells
    let keywords = [
        "if", "then", "else", "elif", "fi", "case", "esac", "for", "select", 
        "while", "until", "do", "done", "in", "function", "time", "coproc"
    ];
    
    // Common commands to highlight
    let commands = [
        "cd", "ls", "grep", "find", "sed", "awk", "cat", "echo", "mkdir", 
        "rm", "cp", "mv", "chmod", "chown", "sudo", "apt", "brew", "yum", 
        "git", "docker", "curl", "wget", "ssh", "touch", "export", "source"
    ];
    
    // First, check if command is empty
    if cmd.trim().is_empty() {
        return result;
    }
    
    // State for tracking quotes
    let mut in_single_quotes = false;
    let mut in_double_quotes = false;
    let mut last_end = 0;
    
    // Track positions of words to highlight
    let mut words = Vec::new();
    let mut current_word_start = None;
    
    // Simple parser to identify words and quotes
    for (i, c) in cmd.char_indices() {
        // Parsing logic to identify tokens
        // ...
    }
    
    // Apply styles to the identified tokens
    for (start, end) in words {
        let word = &cmd[start..end];
        let style = if start == 0 || cmd[..start].trim_end().ends_with(|c| c == ';' || c == '|' || c == '&') {
            // Command position styling
        } else if keywords.contains(&word) {
            // Keyword styling
        } else if word.starts_with('$') {
            // Variable styling
        } else {
            // Default styling
        };
        
        // Build the result
        // ...
    }
    
    result
}
```

### Integration with ratatui v0.30

The syntax highlighting component leverages ratatui v0.30's new features:

```rust
pub fn create_styled_input_lines<'a>(input: &'a str, prompt: &'a str) -> Vec<Line<'a>> {
    let input_lines: Vec<&str> = input.split('\n').collect();
    let mut styled_lines = Vec::new();

    // First line gets the prompt
    if let Some(first_line) = input_lines.first() {
        // Create prompt span with v0.30 styling
        let prompt_span = Span::styled(
            prompt,
            Style::default()
                .fg(DraculaTheme::CYAN)
                .add_modifier(Modifier::BOLD),
        );

        // Highlight the command
        let highlighted_command = highlight_shell_command(first_line);

        // Convert to v0.30 spans
        let mut spans = vec![prompt_span];
        for (style, text) in highlighted_command {
            spans.push(Span::styled(text, style));
        }

        styled_lines.push(Line::from(spans));
    } else {
        // Handle empty input
    }

    // Process continuation lines
    let indent = " ".repeat(prompt.chars().count());
    for line in input_lines.iter().skip(1) {
        // Create indentation and highlighted continuation lines
        // ...
    }

    styled_lines
}
```

### Lazy Loading with OnceLock

For efficient initialization, the component uses Rust's OnceLock pattern:

```rust
// Thread-safe lazy initialization for syntax definitions
static SYNTAXES: std::sync::OnceLock<SyntaxSet> = std::sync::OnceLock::new();
static THEMES: std::sync::OnceLock<ThemeSet> = std::sync::OnceLock::new();

/// Get syntax set with bundled syntaxes
fn get_syntax_set() -> &'static SyntaxSet {
    SYNTAXES.get_or_init(|| SyntaxSet::load_defaults_newlines())
}

/// Get theme set with bundled themes
fn get_theme_set() -> &'static ThemeSet {
    THEMES.get_or_init(ThemeSet::load_defaults)
}
```

## Integration Examples

### Basic Integration with TextareaPrompt

```rust
use ratatui::prelude::*;
use crate::components::TextareaPrompt;

fn main() -> Result<()> {
    // Terminal setup
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let mut textarea = TextareaPrompt::default();
    
    // Render loop
    terminal.draw(|f| {
        let size = f.size();
        let input_area = Rect::new(0, size.height - 5, size.width, 5);
        
        // Draw the textarea with syntax highlighting
        textarea.draw(f, input_area).unwrap();
    })?;
    
    Ok(())
}
```

### Advanced Configuration with Custom Theme

```rust
use crate::highlighting::{init_syntax_highlighting, SyntaxHighlightConfig};

fn main() -> Result<()> {
    // Initialize highlighting with custom config
    init_syntax_highlighting(SyntaxHighlightConfig {
        use_cache: true,
        max_line_length: Some(1000),
        theme: Some("Dracula".to_string()),
    });
    
    // Application code
    // ...
}
```

## Performance Considerations

### Memory Optimization

The syntax highlighting component is designed for minimal memory usage:

1. **Lazy Loading**: Syntax definitions are loaded only when needed
2. **Shared Resources**: Theme and syntax sets are shared across all instances
3. **Efficient Parsing**: Custom lightweight parser for shell commands
4. **Minimal Allocations**: Reuses buffers where possible

### CPU Optimization

For real-time editing performance:

1. **Line-based Processing**: Only processes visible text
2. **Incremental Highlighting**: Only re-highlights changed lines
3. **Complexity Limits**: Optional line length limits to prevent pathological cases

## Compatibility Notes

### ratatui v0.30 Features

This component leverages ratatui v0.30's new features:

1. **Extended Style API**: Uses new modifiers and RGB colors
2. **Line and Span**: Takes advantage of the improved Line and Span types
3. **Buffer Manipulation**: Direct buffer access for optimal rendering

### Migration from syntect-based Highlighting

If migrating from a full syntect-based solution:

1. **Simplified API**: More focused on terminal output with fewer options
2. **Performance**: Optimized specifically for shell commands and real-time editing
3. **Memory Usage**: Significantly lower memory footprint

### Usage in TextareaPrompt

The syntax highlighting component integrates with TextareaPrompt:

```rust
impl TextareaPrompt {
    pub fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Create styled lines using the highlighting component
        let styled_lines = create_styled_input_lines(&self.input, &self.prompt);
        
        // Create the block with proper styling
        let block = create_command_block(&self.completions);
        
        // Create a paragraph with the styled lines
        let input_paragraph = Paragraph::new(styled_lines)
            .block(block)
            .wrap(Wrap { trim: true });
        
        // Render using ratatui v0.30 APIs
        frame.render_widget(input_paragraph, area);
        
        // Set cursor position
        // ...
        
        Ok(())
    }
}
```
