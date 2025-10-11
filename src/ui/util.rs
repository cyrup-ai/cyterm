use ratatui::symbols;

/// Create a standard rounded border set for consistent UI
pub fn rounded_border_set() -> symbols::border::Set<'static> {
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

    // Maximum number of visible lines is constrained by available lines
    // (We use this logic in the render functions directly when taking lines)

    // Adjust cursor_line to be relative to visible window
    let relative_cursor_line = cursor_line - visible_line_start;

    (relative_cursor_line, cursor_col, visible_line_start)
}
