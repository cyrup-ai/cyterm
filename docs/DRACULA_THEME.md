# Dracula Theme

## Overview

The Dracula Theme component implements a consistent color scheme based on the popular Dracula theme for terminal applications. It provides a set of predefined colors and styles for use throughout the UI.

## API Reference

```rust
pub struct DraculaTheme;

impl DraculaTheme {
    // Base colors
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
    pub const WHITE: Color = Color::Rgb(255, 255, 255);
    
    // Common styles
    pub fn normal() -> Style;
    pub fn highlighted() -> Style;
    pub fn selected() -> Style;
    pub fn error() -> Style;
    pub fn warning() -> Style;
    pub fn success() -> Style;
    pub fn prompt() -> Style;
    pub fn code() -> Style;
}
```

## Implementation Details

The Dracula Theme component defines a set of constants and helper methods for consistent styling:

```rust
impl DraculaTheme {
    pub fn normal() -> Style {
        Style::default()
            .fg(Self::FOREGROUND)
            .bg(Self::BACKGROUND)
    }
    
    pub fn highlighted() -> Style {
        Style::default()
            .fg(Self::PINK)
            .add_modifier(Modifier::BOLD)
    }
    
    pub fn selected() -> Style {
        Style::default()
            .fg(Self::FOREGROUND)
            .bg(Self::CURRENT_LINE)
            .add_modifier(Modifier::BOLD)
    }
    
    pub fn error() -> Style {
        Style::default()
            .fg(Self::RED)
            .add_modifier(Modifier::BOLD)
    }
    
    pub fn warning() -> Style {
        Style::default()
            .fg(Self::ORANGE)
            .add_modifier(Modifier::BOLD)
    }
    
    pub fn success() -> Style {
        Style::default()
            .fg(Self::GREEN)
    }
    
    pub fn prompt() -> Style {
        Style::default()
            .fg(Self::CYAN)
            .add_modifier(Modifier::BOLD)
    }
    
    pub fn code() -> Style {
        Style::default()
            .fg(Self::YELLOW)
    }
}
```

## Usage Example

```rust
// Basic style application
let normal_text = Span::styled("Normal text", DraculaTheme::normal());
let highlighted_text = Span::styled("Highlighted", DraculaTheme::highlighted());
let error_text = Span::styled("Error!", DraculaTheme::error());

// Create mixed-style line
let line = Line::from(vec![
    normal_text,
    Span::raw(" "),
    highlighted_text,
    Span::raw(" "),
    error_text,
]);

// Create styled blocks
let block = Block::default()
    .borders(Borders::ALL)
    .style(DraculaTheme::normal())
    .border_style(Style::default().fg(DraculaTheme::COMMENT))
    .title(Span::styled("Title", DraculaTheme::prompt()));

// Apply to widgets
let paragraph = Paragraph::new(vec![line])
    .block(block)
    .style(DraculaTheme::normal());

// Render widget
f.render_widget(paragraph, area);
```

## Semantic Color Usage

The Dracula Theme provides semantic color mappings for different UI elements:

| Element Type | Color | Purpose |
|--------------|-------|---------|
| Background | Dark gray-blue | Main background |
| Text | Off-white | Normal text |
| Comments | Medium gray-blue | Secondary text |
| Prompts | Cyan | Command prompts |
| Keywords | Pink | Programming keywords |
| Functions | Green | Function names |
| Strings | Yellow | String literals |
| Numbers | Purple | Numeric values |
| Operators | Pink | Operators |
| Variables | Purple | Variable names |
| Errors | Red | Error messages |
| Warnings | Orange | Warning messages |
| Success | Green | Success messages |
| Selection | Medium gray-blue | Selected items |

## Integration Points

The Dracula Theme component integrates with:

1. **UI Components**: Provides consistent styling for all widgets
2. **Syntax Highlighting**: Maps syntax elements to theme colors
3. **Command Input**: Styles prompts and input text
4. **Output Buffer**: Styles command output
5. **Status Lines**: Styles status indicators

## Customization

While the Dracula Theme provides a complete set of colors, it can be customized:

```rust
// Create custom theme based on Dracula
pub struct CustomTheme;

impl CustomTheme {
    // Override specific colors
    pub const BACKGROUND: Color = Color::Rgb(30, 30, 40);
    pub const CYAN: Color = Color::Rgb(120, 220, 232);
    
    // Inherit other colors from Dracula
    pub const FOREGROUND: Color = DraculaTheme::FOREGROUND;
    pub const COMMENT: Color = DraculaTheme::COMMENT;
    // ...
    
    // Custom styles
    pub fn custom_style() -> Style {
        Style::default()
            .fg(Self::CYAN)
            .bg(Self::BACKGROUND)
            .add_modifier(Modifier::UNDERLINED)
    }
}
```

This pattern allows for theme inheritance while customizing specific elements.
