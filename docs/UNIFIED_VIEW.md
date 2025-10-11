# Unified View

## Overview

The Unified View component provides a streamlined interface combining command history, output display, and command input in a single coherent view. It implements modern ratatui patterns with proper state separation, widget composition, and efficient rendering using the Line/Span text system.

## API Reference

```rust
/// UnifiedView widget with clean builder pattern
pub struct UnifiedView<'a> {
    /// Block wrapper
    block: Option<Block<'a>>,
    /// Command entries to display
    entries: &'a [CommandEntry],
    /// Command input
    command_input: CommandInput<'a>,
    /// Style for the view
    style: Style,
    /// Highlighting theme
    theme: &'a Theme,
}

/// State for the unified view
pub struct UnifiedViewState {
    /// Scroll offset for command history
    scroll: usize,
    /// Command input state
    input_state: CommandInputState,
    /// Cursor position
    cursor_position: Option<(u16, u16)>,
}

impl<'a> UnifiedView<'a> {
    /// Create a new unified view
    pub fn new(entries: &'a [CommandEntry]) -> Self;
    
    /// Set block for the view
    pub fn block(mut self, block: Block<'a>) -> Self;
    
    /// Set command input
    pub fn command_input(mut self, input: CommandInput<'a>) -> Self;
    
    /// Set style
    pub fn style(mut self, style: Style) -> Self;
    
    /// Set theme
    pub fn theme(mut self, theme: &'a Theme) -> Self;
}

impl<'a> StatefulWidget for UnifiedView<'a> {
    type State = UnifiedViewState;
    
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State);
}
```

## Implementation Details

The Unified View implements the StatefulWidget trait with a clean separation of state and rendering logic:

```rust
impl<'a> StatefulWidget for UnifiedView<'a> {
    type State = UnifiedViewState;
    
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        // Draw block if specified
        let inner_area = match self.block {
            Some(b) => {
                let inner = b.inner(area);
                b.render(area, buf);
                inner
            }
            None => area,
        };
        
        // Create the layout with command at bottom and history above
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(1),     // History content
                Constraint::Length(3),  // Command input area
            ])
            .split(inner_area);
            
        // Calculate visible entries based on scroll state
        let history_area = chunks[0];
        let total_entries = self.entries.len();
        let visible_height = history_area.height as usize;
        
        // Calculate effective scroll position
        let max_scroll = total_entries.saturating_sub(visible_height);
        let scroll = state.scroll.min(max_scroll);
        
        // Create styled entries for display
        let visible_entries = self.entries
            .iter()
            .skip(scroll)
            .take(visible_height);
            
        // Render each entry using Lines and Spans
        for entry in entries.skip(effective_scroll) {
            // Skip if we're past the visible area
            if current_y >= max_y {
                break;
            }

            // Render command with prompt
            let command_lines = create_styled_input_lines(&entry.command, "$ ");
            for line in &command_lines {
                if current_y < max_y {
                    f.render_widget(
                        Paragraph::new(line.clone()),
                        Rect::new(history_area.x, current_y, history_area.width, 1)
                    );
                    current_y += 1;
                }
            }

            // Render command output
            if !entry.output.is_empty() {
                for output_line in &entry.output {
                    if current_y < max_y {
                        // Apply appropriate styling based on line type
                        let style = if output_line.starts_with("Error:") {
                            Style::default().fg(DraculaTheme::RED)
                        } else {
                            Style::default().fg(DraculaTheme::FOREGROUND)
                        };

                        f.render_widget(
                            Paragraph::new(output_line.as_str()).style(style),
                            Rect::new(history_area.x, current_y, history_area.width, 1)
                        );
                        current_y += 1;
                    }
                }
            }

            // Add a blank line between entries for readability
            if current_y < max_y {
                current_y += 1;
            }
        }

        // Render scrollbar for history
        let scrollbar = Scrollbar::default()
            .orientation(ScrollbarOrientation::VerticalRight)
            .symbols(rounded_border_set())
            .begin_symbol(None)
            .end_symbol(None);

        let mut scrollbar_state = ScrollbarState::default()
            .content_length(total_entries)
            .position(effective_scroll);

        f.render_stateful_widget(
            scrollbar,
            history_area,
            &mut scrollbar_state
        );
    }

    // Command input area at the bottom
    let command_area = layout[1];
    
    // Create command block with completions
    let command_block = create_command_block(&app.completions);
    
    // Create styled input lines with prompt
    let input_lines = create_styled_input_lines(&app.input, "$ ");
    
    // Render command input
    f.render_widget(
        Paragraph::new(input_lines)
            .block(command_block)
            .wrap(Wrap { trim: true }),
        command_area
    );

    // Set cursor position for input
    if app.show_cursor {
        let (x, y) = calculate_cursor_position(&app.input, app.cursor_position, "$ ");
        f.set_cursor(
            command_area.x + x + 1, // +1 for block border
            command_area.y + y + 1  // +1 for block border
        );
    }

    // Render throbber for active processes
    if app.has_running_processes() {
        let throbber = Throbber::new()
            .with_position(command_area.x + command_area.width - 3, command_area.y);
        
        f.render_widget(throbber, command_area);
    }
}
```

## Layout Structure

The Unified View creates a vertical layout with two main sections:

1. **History Area (Top)**:
   - Displays previous commands with their output
   - Implements scrolling for viewing history
   - Shows styled commands with proper prompt
   - Differentiates between normal output and errors

2. **Command Input Area (Bottom)**:
   - Provides command input with syntax highlighting
   - Shows completion suggestions when available
   - Maintains proper cursor positioning for editing
   - Displays a throbber when processes are running

## Scrolling Implementation

The component implements efficient scrolling to navigate through command history:

```rust
// Calculate scrolling to show the most recent entries
let total_entries = app.entries.len();
let entries_to_show = std::cmp::min(total_entries, history_area.height as usize);
let effective_scroll = if total_entries > entries_to_show {
    app.scroll_position.min(total_entries - entries_to_show)
} else {
    0
};

// Only render visible entries based on scroll position
for entry in entries.skip(effective_scroll) {
    // Rendering logic...
}

// Render scrollbar for visual feedback
let scrollbar = Scrollbar::default()
    .orientation(ScrollbarOrientation::VerticalRight)
    .symbols(rounded_border_set())
    .begin_symbol(None)
    .end_symbol(None);

let mut scrollbar_state = ScrollbarState::default()
    .content_length(total_entries)
    .position(effective_scroll);

f.render_stateful_widget(
    scrollbar,
    history_area,
    &mut scrollbar_state
);
```

## Usage Example

The Unified View is typically used as the main rendering component for the application:

```rust
fn ui(f: &mut Frame, app: &App) {
    // Get terminal size
    let size = f.size();
    
    // Draw unified view
    draw_unified_view(f, app, size);
}

fn main() -> Result<()> {
    // Terminal setup
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    
    // Application state
    let mut app = App::new();
    
    // Event loop
    loop {
        // Draw UI
        terminal.draw(|f| {
            ui(f, &app);
        })?;
        
        // Handle events
        if let Event::Key(key) = event::read()? {
            if key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL {
                break;
            }
            
            // Handle other keys
            app.handle_key(key);
        }
        
        // Update app state
        app.update();
    }
    
    Ok(())
}
```

## Integration Points

The Unified View component integrates with:

1. **Application State**: Retrieves and displays app state
2. **Command Input**: Renders command input with syntax highlighting
3. **Command History**: Displays command history with output
4. **Process Manager**: Shows active process indicators
5. **Throbber**: Indicates running processes
6. **Scrolling**: Provides navigation through command history

## Performance Considerations

1. **Efficient Rendering**: Only renders visible entries
2. **Scroll Optimization**: Calculates effective scroll position to avoid redundant rendering
3. **Layout Efficiency**: Uses minimal constraints for optimal space usage
4. **Visual Clarity**: Maintains clean separation between components while ensuring cohesive appearance
