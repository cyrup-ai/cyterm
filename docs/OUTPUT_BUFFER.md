# Output Buffer

## Overview

The Output Buffer component manages the storage and display of command execution output following modern ratatui patterns. It implements the StatefulWidget trait with proper state separation, uses the Line/Span system for rich text rendering, and follows the "Hidden Box/Pin" pattern for thread-safe async updates.

## API Reference

```rust
/// OutputBuffer widget for displaying command output
pub struct OutputBuffer<'a> {
    /// Block for wrapping the output
    block: Option<Block<'a>>,
    /// Style for the widget
    style: Style,
    /// Style for timestamps (if shown)
    timestamp_style: Style,
    /// Whether to show timestamps
    show_timestamps: bool,
    /// Highlighting configuration
    highlight_config: Option<HighlightConfig<'a>>,
    /// Scroll indicator (if visible)
    scroll_indicator: Option<ScrollIndicator>,
}

/// State for the OutputBuffer widget
pub struct OutputBufferState {
    /// Lines of output (using Line for efficient rendering)
    lines: Vec<OutputLine>,
    /// Current scroll position
    scroll: usize,
    /// Maximum number of lines to store
    capacity: usize,
    /// Shared state for thread-safe updates
    shared: Arc<Mutex<OutputBufferShared>>,
}

/// A single line in the output buffer
pub struct OutputLine {
    /// Content as a Line for efficient rendering
    content: Line<'static>,
    /// When the line was added
    timestamp: DateTime<Utc>,
}

/// Thread-safe shared state for async updates
struct OutputBufferShared {
    /// Lines of output
    lines: VecDeque<OutputLine>,
    /// Maximum number of lines to store
    capacity: usize,
    /// Whether buffer has changed since last sync
    dirty: bool,
}

/// Writer implementation for output buffer
pub struct OutputWriter {
    /// Shared state with the OutputBuffer
    shared: Arc<Mutex<OutputBufferShared>>,
    /// Current line being built
    line_buffer: String,
    /// Default style for new lines
    style: Style,
}

impl<'a> OutputBuffer<'a> {
    /// Create a new output buffer widget
    pub fn new() -> Self;
    
    /// Wrap the widget in a block
    pub fn block(mut self, block: Block<'a>) -> Self;
    
    /// Set the widget style
    pub fn style(mut self, style: Style) -> Self;
    
    /// Enable or disable timestamps
    pub fn show_timestamps(mut self, show: bool) -> Self;
    
    /// Set timestamp style
    pub fn timestamp_style(mut self, style: Style) -> Self;
    
    /// Configure syntax highlighting
    pub fn highlight_config(mut self, config: HighlightConfig<'a>) -> Self;
    
    /// Add scroll indicator
    pub fn scroll_indicator(mut self, indicator: ScrollIndicator) -> Self;
}

impl<'a> StatefulWidget for OutputBuffer<'a> {
    type State = OutputBufferState;
    
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State);
}

impl OutputBufferState {
    /// Create a new state with specified capacity
    pub fn new(capacity: usize) -> Self;
    
    /// Append a line to the buffer
    pub fn append_line(&mut self, line: &str);
    
    /// Append a styled line to the buffer
    pub fn append_styled_line(&mut self, content: impl Into<Line<'static>>);
    
    /// Clear all lines from the buffer
    pub fn clear(&mut self);
    
    /// Get a writer interface for the buffer
    pub fn writer(&self, style: Style) -> OutputWriter;
    
    /// Scroll up by specified number of lines
    pub fn scroll_up(&mut self, lines: usize);
    
    /// Scroll down by specified number of lines
    pub fn scroll_down(&mut self, lines: usize);
    
    /// Set absolute scroll position
    pub fn set_scroll(&mut self, position: usize);
    
    /// Sync with shared state (pull new lines)
    pub fn sync(&mut self);
    
    /// Get current line count
    pub fn line_count(&self) -> usize;
    
    /// Get current scroll position
    pub fn scroll(&self) -> usize;
}

impl Write for OutputWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize>;
    fn flush(&mut self) -> std::io::Result<()>;
}
```

## Implementation Details

The Output Buffer implements the StatefulWidget pattern and follows the "Hidden Box/Pin" pattern for thread-safe access and asynchronous updates:

```rust
impl<'a> StatefulWidget for OutputBuffer<'a> {
    type State = OutputBufferState;
    
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        // Sync with shared state first to get latest lines
        state.sync();
        
        // Apply the block if specified and get inner area
        let inner_area = match self.block {
            Some(b) => {
                let inner = b.inner(area);
                b.render(area, buf);
                inner
            }
            None => area,
        };
        
        // Calculate visible lines based on scroll state
        let total_lines = state.lines.len();
        let visible_height = inner_area.height as usize;
        
        // Nothing to render if no lines
        if total_lines == 0 {
            return;
        }
        
        // Calculate actual scroll position (capped to valid range)
        let max_scroll = total_lines.saturating_sub(visible_height);
        let scroll = state.scroll.min(max_scroll);
        
        // Get the visible lines
        let visible_lines = state.lines.iter()
            .skip(scroll)
            .take(visible_height);
            
        // Render each line
        for (i, line) in visible_lines.enumerate() {
            let y = inner_area.y + i as u16;
            
            // Create the line content
            let mut content = line.content.clone();
            
            // Add timestamp if configured
            if self.show_timestamps {
                let timestamp = line.timestamp.format("%H:%M:%S").to_string();
                let styled_timestamp = Span::styled(timestamp, self.timestamp_style);
                
                // Create line with timestamp prefix
                content = Line::from(vec![
                    styled_timestamp,
                    Span::raw(" "),
                    Span::raw("|"),
                    Span::raw(" "),
                ]).append(content);
            }
            
            // Render the line
            let line_area = Rect::new(inner_area.x, y, inner_area.width, 1);
            content.render(line_area, buf);
        }
        
        // Render scroll indicator if configured and needed
        if let Some(indicator) = self.scroll_indicator {
            if total_lines > visible_height {
                let progress = scroll as f32 / max_scroll as f32;
                match indicator {
                    ScrollIndicator::Bar => {
                        // Render vertical scroll bar
                        let bar_height = ((visible_height as f32 / total_lines as f32) 
                                         * visible_height as f32).max(1.0) as usize;
                        let bar_offset = (progress * (visible_height - bar_height) as f32) as usize;
                        
                        for i in 0..bar_height {
                            let y = inner_area.y + (bar_offset + i) as u16;
                            let x = inner_area.x + inner_area.width - 1;
                            buf.get_mut(x, y).set_symbol("█");
                        }
                    },
                    ScrollIndicator::Text => {
                        // Render text indicating position
                        let status = format!("[{}/{}]", scroll + 1, total_lines);
                        let status_span = Span::styled(status, Style::default().fg(Color::Gray));
                        let width = status.len() as u16;
                        let status_area = Rect::new(
                            inner_area.x + inner_area.width - width,
                            inner_area.y + inner_area.height - 1,
                            width,
                            1
                        );
                        Line::from(status_span).render(status_area, buf);
                    }
                }
            }
        }
    }
}

impl OutputBufferState {
    pub fn new(capacity: usize) -> Self {
        let shared = Arc::new(Mutex::new(OutputBufferShared {
            lines: VecDeque::with_capacity(capacity),
            capacity,
            dirty: false,
        }));
        
        Self {
            lines: Vec::new(),
            scroll: 0,
            capacity,
            shared,
        }
    }
    
    pub fn append_line(&mut self, line: &str) {
        // Convert to Line for efficient rendering
        let content = Line::from(line.to_string());
        self.append_styled_line(content);
    }
    
    pub fn append_styled_line(&mut self, content: impl Into<Line<'static>>) {
        let mut shared = self.shared.lock().unwrap();
        
        // Add new line
        shared.lines.push_back(OutputLine {
            content: content.into(),
            timestamp: Utc::now(),
        });
        
        // Trim if over capacity
        while shared.lines.len() > shared.capacity {
            shared.lines.pop_front();
        }
        
        shared.dirty = true;
    }
    
    pub fn sync(&mut self) {
        let mut shared = self.shared.lock().unwrap();
        
        if shared.dirty {
            // Copy lines from shared state
            self.lines = shared.lines.iter().cloned().collect();
            shared.dirty = false;
        }
    }
    
    pub fn writer(&self, style: Style) -> OutputWriter {
        OutputWriter {
            shared: Arc::clone(&self.shared),
            line_buffer: String::new(),
            style,
        }
    }
}

impl Write for OutputWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // Convert buffer to string
        let s = match std::str::from_utf8(buf) {
            Ok(s) => s,
            Err(_) => return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Non-UTF8 data encountered",
            )),
        };
        
        // Process each character
        for c in s.chars() {
            if c == '\n' {
                // Line complete, add to buffer
                let line = std::mem::take(&mut self.line_buffer);
                let mut shared = self.shared.lock().unwrap();
                
                // Convert to styled Line with proper spans
                let styled_content = Line::from(Span::styled(line, self.style));
                
                shared.lines.push_back(OutputLine {
                    content: styled_content,
                    timestamp: Utc::now(),
                });
                
                // Trim if over capacity
                while shared.lines.len() > shared.capacity {
                    shared.lines.pop_front();
                }
                
                shared.dirty = true;
            } else {
                // Add character to line buffer
                self.line_buffer.push(c);
            }
        }
        
        Ok(buf.len())
    }
    
    fn flush(&mut self) -> std::io::Result<()> {
        // If there's content in the line buffer, force it into the output
        if !self.line_buffer.is_empty() {
            let line = std::mem::take(&mut self.line_buffer);
            let mut shared = self.shared.lock().unwrap();
            
            // Convert to styled Line with proper spans
            let styled_content = Line::from(Span::styled(line, self.style));
            
            shared.lines.push_back(OutputLine {
                content: styled_content,
                timestamp: Utc::now(),
            });
            
            // Trim if over capacity
            while shared.lines.len() > shared.capacity {
                shared.lines.pop_front();
            }
            
            shared.dirty = true;
        }
        
        Ok(())
    }
}
```

## Usage Example

```rust
// Create widget and state
let output_widget = OutputBuffer::new()
    .block(Block::default().borders(Borders::ALL).title("Output"))
    .style(Style::default().fg(Color::White))
    .show_timestamps(true)
    .timestamp_style(Style::default().fg(Color::Gray));

let mut state = OutputBufferState::new(1000);

// Manually add lines
state.append_line("Command started");

// Add styled content
let styled_output = Line::from(vec![
    Span::styled("Success: ", Style::default().fg(Color::Green)),
    Span::raw("Operation completed")
]);
state.append_styled_line(styled_output);

// Get writer interface for command output
let mut writer = state.writer(Style::default());
writeln!(writer, "Command output line 1").unwrap();
writeln!(writer, "Command output line 2").unwrap();
writer.flush().unwrap();

// Render the widget with state
f.render_stateful_widget(output_widget, chunks[0], &mut state);
output_buffer.append_styled_line("Error: File not found", 
    Style::default().fg(Color::Red));

// Get writer for command output
let mut writer = output_buffer.writer();

// Use with process output
let mut process = Command::new("ls")
    .arg("-la")
    .stdout(Stdio::piped())
    .spawn()?;

// Stream command output to buffer
std::io::copy(&mut process.stdout.take().unwrap(), &mut writer)?;
writer.flush()?;

// Synchronize buffer before rendering
output_buffer.sync();

// Display visible portion in UI
let visible_lines = output_buffer.visible_lines(30);
let lines: Vec<Line> = visible_lines
    .iter()
    .map(|line| Line::styled(&line.content, line.style))
    .collect();

// Create and render paragraph
let paragraph = Paragraph::new(lines)
    .block(Block::default().borders(Borders::ALL).title("Output"));
frame.render_widget(paragraph, output_area);

// Handle scrolling
if key == KeyCode::PageUp {
    output_buffer.scroll_up(10);
} else if key == KeyCode::PageDown {
    output_buffer.scroll_down(10);
}
```

## ANSI Support

The Output Buffer can be enhanced with ANSI escape sequence parsing for colored terminal output:

```rust
pub fn append_ansi_line(&self, line: &str) {
    // Parse ANSI escape sequences
    let mut parser = ansi_parser::AnsiParser::new(line);
    let mut styled_segments = Vec::new();
    let mut current_style = Style::default();
    
    for item in parser {
        match item {
            ansi_parser::Output::TextBlock(text) => {
                styled_segments.push((current_style, text.to_string()));
            },
            ansi_parser::Output::Escape(code) => {
                // Update current style based on ANSI code
                current_style = apply_ansi_code(current_style, code);
            }
        }
    }
    
    // Create output line with segments
    let mut inner = self.inner.lock().unwrap();
    inner.lines.push_back(OutputLine {
        content: line.to_string(),
        style: Style::default(),
        timestamp: Utc::now(),
        segments: Some(styled_segments),
    });
    
    // Trim if over capacity
    while inner.lines.len() > inner.max_lines {
        inner.lines.pop_front();
    }
}
```

## Integration Points

The Output Buffer component integrates with:

1. **Process Manager**: Captures process output
2. **UI Rendering**: Displays command output in the terminal
3. **Command Execution**: Stores command results
4. **Event Handling**: Handles scroll events for navigation

## Performance Considerations

1. **Circular Buffer**: Efficient storage with automatic trimming
2. **Lazy Synchronization**: Only copies data when needed for rendering
3. **Writer Interface**: Streaming interface for real-time updates
4. **Thread Safety**: Mutex protection for concurrent access
5. **Optimized Rendering**: Only processes visible lines for display
