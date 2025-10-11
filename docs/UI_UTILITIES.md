# UI Utilities

## Overview

The UI Utilities component provides a collection of helper functions for consistent UI rendering and cursor positioning across the application. These utilities ensure visual consistency and simplify common UI operations.

## API Reference

```rust
/// Create a standard rounded border set for consistent UI
pub fn rounded_border_set() -> symbols::border::Set;

/// Calculate cursor position in multiline input
pub fn calculate_cursor_position(input_str: &str, cursor_pos: usize) -> (usize, usize, usize);
```

## Implementation Details

The UI Utilities component provides standardized functions for UI operations:

```rust
/// Create a standard rounded border set for consistent UI
pub fn rounded_border_set() -> symbols::border::Set {
    symbols::border::Set {
        top_left: symbols::line::ROUNDED_TOP_LEFT,         // '╭'
        top_right: symbols::line::ROUNDED_TOP_RIGHT,       // '╮'
        bottom_left: symbols::line::ROUNDED_BOTTOM_LEFT,   // '╰'
        bottom_right: symbols::line::ROUNDED_BOTTOM_RIGHT, // '╯'
        vertical_left: symbols::line::VERTICAL,
        vertical_right: symbols::line::VERTICAL,
        horizontal_top: symbols::line::HORIZONTAL,
        horizontal_bottom: symbols::line::HORIZONTAL,
    }
}

/// Calculate cursor position in multiline input
pub fn calculate_cursor_position(input_str: &str, cursor_pos: usize) -> (usize, usize, usize) {
    let mut chars_counted = 0;
    let mut cursor_line = 0;
    let mut cursor_col = 0;
    let mut visible_line_start = 0;

    // Split the input into lines
    let lines: Vec<&str> = input_str.split('\n').collect();

    // Find which line contains the cursor
    for (i, line) in lines.iter().enumerate() {
        let line_len = line.len() + 1; // +1 for the newline
        if chars_counted + line_len > cursor_pos {
            cursor_line = i;
            cursor_col = cursor_pos - chars_counted;
            break;
        }
        chars_counted += line_len;
    }

    // Determine visible window for scrolling
    // For simplicity, we'll show at most 3 lines at a time
    const MAX_VISIBLE_LINES: usize = 3;

    if cursor_line >= MAX_VISIBLE_LINES {
        visible_line_start = cursor_line - MAX_VISIBLE_LINES + 1;
    }

    // Adjust cursor_line to be relative to visible window
    let relative_cursor_line = cursor_line - visible_line_start;

    (relative_cursor_line, cursor_col, visible_line_start)
}
```

## Usage Example

```rust
// Create a block with rounded borders
let block = Block::default()
    .borders(Borders::ALL)
    .border_type(BorderType::Rounded)
    .border_set(rounded_border_set())
    .title("Command Input");

// Render the block
f.render_widget(block, area);

// Calculate cursor position for multiline input
let input = "first line\nsecond line";
let cursor_pos = 15; // Position after "second li"

let (line, column, scroll_offset) = calculate_cursor_position(input, cursor_pos);

// Set cursor in terminal
f.set_cursor(
    area.x + 1 + column as u16, // +1 for block border
    area.y + 1 + line as u16    // +1 for block border
);

// If using scrolling, only render visible lines
let visible_lines = input
    .split('\n')
    .skip(scroll_offset)
    .take(3) // Show 3 lines at most
    .collect::<Vec<&str>>();

// Create and render paragraph with visible lines
let paragraph = Paragraph::new(visible_lines.join("\n"));
f.render_widget(paragraph, inner_area);
```

## Border Style Guide

The rounded border set provides a consistent and modern UI appearance:

```
╭──────────────╮
│ Content here │
│              │
╰──────────────╯
```

This style is preferred over the default sharp corners for a more polished look. The rounded borders should be used for:

1. Command input boxes
2. Dialog windows
3. Information panels
4. Selection menus

For nested UI elements, consistency should be maintained by using the same border style throughout the hierarchy.

## Cursor Positioning Logic

The cursor positioning function handles these scenarios:

1. **Single-line Input**: Places the cursor at the correct column
2. **Multi-line Input**: Determines both the line and column for the cursor
3. **Scrolling Text**: Calculates which portion of the text should be visible
4. **Window Constraints**: Adjusts for limited viewport height

The function returns three values:
- **line**: Line number relative to the visible window (0-indexed)
- **column**: Column position within the line (0-indexed)
- **scroll_offset**: Number of lines to skip for scrolling

## Integration Points

The UI Utilities component integrates with:

1. **Command Input**: Provides cursor positioning for editing
2. **Tab View**: Supplies consistent border styling
3. **Unified View**: Enables proper scrolling and cursor placement
4. **Dialog Components**: Ensures consistent visual styling

## Maintainability Considerations

1. **Central Definition**: Border styles are defined once and reused
2. **Calculation Abstraction**: Complex cursor logic is encapsulated
3. **Consistent Appearance**: All UI elements use the same styling primitives
4. **Scrolling Support**: Built-in handling for limited viewport space
