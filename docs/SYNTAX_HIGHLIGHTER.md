# Syntax Highlighter

## Overview

The Syntax Highlighter component provides real-time syntax highlighting for command input and code display in the terminal UI. It integrates the syntect library with ratatui's styling system.

## API Reference

```rust
/// Highlight a shell command with simple syntax highlighting
pub fn highlight_shell_command(cmd: &str) -> Vec<(Style, String)>;

/// Apply syntax highlighting to text
pub fn highlight_text(
    text: &str,
    syntax: Option<&SyntaxReference>,
) -> Option<Vec<Vec<(Style, String)>>>;

/// Convert a syntect style to a ratatui style
pub fn convert_style(style: &SyntectStyle) -> Style;

/// Get syntax set with bundled syntaxes
pub fn get_syntax_set() -> &'static SyntaxSet;

/// Get theme set with bundled themes
pub fn get_theme_set() -> &'static ThemeSet;

/// Get syntax for a given filename
pub fn get_syntax_for_file(filename: &str) -> Option<&'static SyntaxReference>;
```

## Implementation Details

The Syntax Highlighter uses syntect for highlighting while providing optimized performance through lazy loading and caching:

```rust
// Lazy-loaded syntax and theme sets
static SYNTAXES: std::sync::OnceLock<SyntaxSet> = std::sync::OnceLock::new();
static THEMES: std::sync::OnceLock<ThemeSet> = std::sync::OnceLock::new();

pub fn highlight_shell_command(cmd: &str) -> Vec<(Style, String)> {
    let mut result = Vec::new();
    let mut chars = cmd.chars().peekable();
    
    // Track current token
    let mut current_token = String::new();
    let mut in_quotes = false;
    let mut in_single_quotes = false;
    
    // Keywords to highlight
    let keywords = ["if", "then", "else", "fi", "for", "while", "do", "done", /* ... */];
    
    while let Some(c) = chars.next() {
        match c {
            // Handle quotes, spaces, pipes, etc.
            '"' if !in_single_quotes => {
                // Handle double quotes
                if !current_token.is_empty() {
                    // Add current token with appropriate style
                    add_token(&mut result, &current_token, in_quotes);
                    current_token.clear();
                }
                current_token.push(c);
                in_quotes = !in_quotes;
            },
            // Other cases for different syntactic elements
            // ...
            
            // Default case: add character to current token
            _ => {
                current_token.push(c);
            }
        }
    }
    
    // Add any remaining token
    if !current_token.is_empty() {
        add_token(&mut result, &current_token, in_quotes);
    }
    
    result
}

fn add_token(result: &mut Vec<(Style, String)>, token: &str, in_quotes: bool) {
    // Determine style based on token type
    let style = if in_quotes {
        Style::default().fg(DraculaTheme::GREEN)
    } else if token.starts_with('$') {
        // Variable
        Style::default().fg(DraculaTheme::PURPLE)
    } else if is_keyword(token) {
        // Keyword
        Style::default().fg(DraculaTheme::PINK)
    } else if is_command(token) {
        // Command
        Style::default().fg(DraculaTheme::YELLOW)
    } else {
        // Default
        Style::default().fg(DraculaTheme::WHITE)
    };
    
    result.push((style, token.to_string()));
}

pub fn highlight_text(
    text: &str,
    syntax: Option<&SyntaxReference>,
) -> Option<Vec<Vec<(Style, String)>>> {
    let syntax_set = get_syntax_set();
    let theme_set = get_theme_set();
    
    // Get syntax and theme
    let syntax = syntax.or_else(|| syntax_set.find_syntax_plain_text())?;
    let theme = &theme_set.themes["Dracula"];
    
    // Create syntax highlighter
    let mut highlighter = syntect::easy::HighlightLines::new(syntax, theme);
    
    // Highlight each line
    let mut result = Vec::new();
    for line in text.lines() {
        // Highlight line
        let ranges = highlighter.highlight_line(line, syntax_set)?;
        
        // Convert to ratatui styles
        let mut line_result = Vec::new();
        for (style, text) in ranges {
            line_result.push((convert_style(&style), text.to_string()));
        }
        
        result.push(line_result);
    }
    
    Some(result)
}
```

## Usage Example

```rust
// Highlight shell command
let highlighted_command = highlight_shell_command("ls -la | grep .txt");

// Create styled spans for UI
let mut spans = Vec::new();
for (style, text) in highlighted_command {
    spans.push(Span::styled(text, style));
}

// Create line for paragraph widget
let line = Line::from(spans);
let paragraph = Paragraph::new(vec![line]);

// Render paragraph
f.render_widget(paragraph, area);

// Highlight multi-line text with syntax detection
let code = "fn main() {\n    println!(\"Hello, world!\");\n}";
let syntax = get_syntax_for_file("main.rs");

if let Some(highlighted_lines) = highlight_text(code, syntax) {
    // Convert to ratatui Lines
    let lines: Vec<Line> = highlighted_lines
        .into_iter()
        .map(|line| {
            let spans: Vec<Span> = line
                .into_iter()
                .map(|(style, text)| Span::styled(text, style))
                .collect();
            Line::from(spans)
        })
        .collect();
    
    // Create and render paragraph
    let paragraph = Paragraph::new(lines);
    f.render_widget(paragraph, area);
}
```

## Supported Languages

The Syntax Highlighter component supports syntax highlighting for many languages through syntect, including:

1. **Shell**: Bash, Zsh, Fish
2. **Programming**: Rust, Python, JavaScript, C/C++
3. **Markup**: Markdown, HTML, XML
4. **Data**: JSON, YAML, TOML
5. **Config**: Ini, Dockerfile

## Integration Points

The Syntax Highlighter component integrates with:

1. **Command Input**: Highlights shell commands as they're typed
2. **Output Display**: Highlights command output based on content
3. **UI Styling**: Provides styled text for widgets
4. **Theme System**: Uses Dracula theme for consistent styling

## Performance Considerations

1. **Lazy Loading**: Syntax and theme definitions are loaded only when needed
2. **Static Storage**: Uses OnceLock for thread-safe singleton access
3. **Simple Commands**: Basic shell highlighting avoids full syntect for simple cases
4. **Line-by-Line**: Processes text line by line to avoid large memory allocations
