# Command Input

## Overview

The Command Input component provides a styled input area for entering shell commands with real-time syntax highlighting and prompt display. It integrates with the syntax highlighting system and follows the Dracula theme styling.

## API Reference

```rust
/// Create command input line with appropriate styling
pub fn create_styled_input_lines<'a>(input_str: &'a str, prompt: &'a str) -> Vec<Line<'a>>;

/// Create a command input block with styled borders
pub fn create_command_block(completions: &[String]) -> Block<'static>;
```

## Implementation Details

The Command Input component processes user input and applies appropriate styling:

```rust
pub fn create_styled_input_lines<'a>(input_str: &'a str, prompt: &'a str) -> Vec<Line<'a>> {
    let input_lines: Vec<&str> = input_str.split('\n').collect();
    let mut styled_lines = Vec::new();

    // First line gets the prompt
    if let Some(first_line) = input_lines.first() {
        // Create prompt span
        let prompt_span = Span::styled(
            prompt,
            Style::default()
                .fg(DraculaTheme::CYAN)
                .add_modifier(Modifier::BOLD),
        );

        // Highlight the command with shell-like syntax highlighting
        let highlighted_command = highlighting::highlight_shell_command(first_line);

        // Convert highlighted segments to spans
        let mut spans = vec![prompt_span];
        for (style, text) in highlighted_command {
            spans.push(Span::styled(text, style));
        }

        styled_lines.push(Line::from(spans));
    } else {
        // Empty input, just show prompt
        styled_lines.push(Line::from(vec![Span::styled(
            prompt,
            Style::default()
                .fg(DraculaTheme::CYAN)
                .add_modifier(Modifier::BOLD),
        )]));
    }

    // Additional lines don't get the prompt but are still highlighted
    for line in input_lines.iter().skip(1) {
        let highlighted_line = highlighting::highlight_shell_command(line);
        
        // Convert to spans with padding to align with prompt
        let mut spans = Vec::new();
        
        // Add padding to align with prompt
        spans.push(Span::styled(
            " ".repeat(prompt.chars().count()),
            Style::default(),
        ));
        
        // Add highlighted content
        for (style, text) in highlighted_line {
            spans.push(Span::styled(text, style));
        }
        
        styled_lines.push(Line::from(spans));
    }

    styled_lines
}

pub fn create_command_block(completions: &[String]) -> Block<'static> {
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(DraculaTheme::COMMENT))
        .style(Style::default().bg(DraculaTheme::BACKGROUND));
    
    // If there are completions, add them to the title
    if !completions.is_empty() {
        // Format completions for display
        let completion_str = completions
            .iter()
            .take(5) // Limit visible completions
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .join(" | ");
        
        // Add ellipsis if there are more completions
        let title_str = if completions.len() > 5 {
            format!("{} | ...", completion_str)
        } else {
            completion_str
        };
        
        // Set title with styled completions
        block = block.title(Span::styled(
            title_str,
            Style::default()
                .fg(DraculaTheme::PURPLE)
                .add_modifier(Modifier::ITALIC),
        ));
    }
    
    block
}
```

## Usage Example

```rust
// Create input state
let input_value = "ls -la | grep .txt";
let prompt = "$ ";
let completions = vec!["txt".to_string(), "md".to_string()];

// Create styled input lines
let styled_lines = create_styled_input_lines(input_value, prompt);

// Create command block with completions
let block = create_command_block(&completions);

// Create paragraph widget with input lines
let paragraph = Paragraph::new(styled_lines)
    .block(block)
    .wrap(Wrap { trim: true });

// Render widget
f.render_widget(paragraph, area);

// Set cursor position for editing
let cursor_x = prompt.chars().count() as u16 + input_value.chars().count() as u16;
f.set_cursor(area.x + 1 + cursor_x, area.y + 1);
```

## Styling

The Command Input component uses the Dracula theme for consistent styling:

1. **Prompt**: Cyan, bold
2. **Commands**: Yellow
3. **Arguments**: White
4. **Options**: Blue
5. **Strings**: Green
6. **Variables**: Purple
7. **Operators**: Pink
8. **Border**: Gray/Comment color
9. **Background**: Dark background

## Integration Points

The Command Input component integrates with:

1. **Syntax Highlighting**: Highlights shell commands as they're typed
2. **Completion System**: Displays available completions in the title
3. **Command History**: Shows history when navigating
4. **UI Rendering**: Provides styled input for rendering

## UX Considerations

1. **Multi-line Support**: Handles commands that span multiple lines
2. **Prompt Alignment**: Properly aligns multi-line input with the prompt
3. **Completion Display**: Shows available completions in an unobtrusive way
4. **Visual Feedback**: Clear visual indication of syntax elements
5. **Cursor Positioning**: Proper cursor placement for editing
