# Ratatui v0.30 Rendering System

This document provides a comprehensive overview of the rendering system in ratatui v0.30, with specific examples of how to implement custom widgets and handle state management.

## Table of Contents

1. [Architecture Overview](#architecture-overview)
2. [Core Components](#core-components)
3. [Widget Implementation](#widget-implementation)
4. [State Management](#state-management)
5. [Buffer Manipulation](#buffer-manipulation)
6. [FrameExt and Rendering APIs](#frameext-and-rendering-apis)
7. [Code Examples](#code-examples)
8. [Migration Guide](#migration-guide)

## Architecture Overview

Ratatui v0.30 introduces a significant architectural change by splitting the crate into several specialized sub-crates:

```
┌───────────────────┐     ┌───────────────────┐
│   ratatui-core    │────▶│  ratatui-widgets  │
└───────────────────┘     └───────────────────┘
         ▲                         ▲
         │                         │
┌───────────────────┐     ┌───────────────────┐
│ ratatui-crossterm │     │ Custom Widgets    │
└───────────────────┘     └───────────────────┘
```

This split provides several benefits:
- **Stability**: Core types can maintain API stability while widgets evolve
- **Flexibility**: Backend implementations can evolve independently
- **Composability**: Custom widgets can depend only on the core

## Core Components

### ratatui-core

The core crate contains the fundamental types and traits:

1. **Layout Types**:
   - `Rect`: Represents a rectangular area
   - `Size`: Represents width and height
   - `Constraint`: Defines sizing rules for layouts
   - `Layout`: Arranges widgets on screen

2. **Style Types**:
   - `Color`: Terminal colors (RGB, Indexed, etc.)
   - `Style`: Visual styling (foreground, background, modifiers)
   - `Modifier`: Text effects (bold, italic, etc.)

3. **Buffer System**:
   - `Buffer`: Represents the terminal content
   - `Cell`: Individual character with style information
   - `Line`: A horizontal line of text with styling

4. **Widget Trait**:
   - The fundamental trait for all visual elements

### ratatui-widgets

Contains the standard widget implementations:

- `Block`: Border and title container
- `Paragraph`: Multi-line text with wrapping
- `List`: Scrollable list of items
- `Table`: Tabular data with headers
- `Gauge` and `Bar`: Progress indicators
- `Chart`: Data visualization
- And many more...

## Widget Implementation

### Basic Widget Pattern

In ratatui v0.30, widgets implement the `Widget` trait, which has a single `render` method:

```rust
impl Widget for MyWidget {
    fn render(self, area: Rect, buf: &mut Buffer);
}
```

Key points:
- Widgets take ownership of self (render consumes the widget)
- Rendering is done directly to the Buffer
- No state is stored in the widget itself

### Stateful Widget Pattern

For widgets that need to maintain state between renders:

```rust
pub struct MyStatefulWidget<'a> {
    items: &'a [String],
    style: Style,
}

pub struct MyWidgetState {
    selected: Option<usize>,
    offset: usize,
}

impl<'a> MyStatefulWidget<'a> {
    pub fn new(items: &'a [String]) -> Self {
        Self {
            items,
            style: Style::default(),
        }
    }
    
    pub fn render_stateful(self, area: Rect, buf: &mut Buffer, state: &mut MyWidgetState) {
        // Rendering logic with access to state
    }
}
```

## State Management

### Component Trait

For complex UI components, it's common to implement a `Component` trait:

```rust
pub trait Component {
    fn init(&mut self, area: Size) -> Result<()>;
    fn handle_events(&mut self, event: Option<Event>) -> Result<Option<Action>>;
    fn update(&mut self, action: Action) -> Result<Option<Action>>;
    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()>;
}
```

This pattern integrates event handling with rendering in a cohesive unit.

### Hidden Box/Pin Pattern

For components with async functionality, the "Hidden Box/Pin" pattern is recommended:

```rust
pub struct AsyncComponent {
    // State variables
    state: ComponentState,
    // Communication channels
    tx: UnboundedSender<Message>,
    rx: UnboundedReceiver<Message>,
}

impl AsyncComponent {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        
        // Spawn background task
        let tx_clone = tx.clone();
        tokio::spawn(async move {
            // Async work
            // ...
            tx_clone.send(Message::Result(result)).unwrap();
        });
        
        Self {
            state: ComponentState::default(),
            tx,
            rx,
        }
    }
    
    // Synchronous interface methods
    pub fn process(&mut self) -> Result<()> {
        // Check for messages from async task
        while let Ok(msg) = self.rx.try_recv() {
            // Handle message
        }
        Ok(())
    }
}
```

## Buffer Manipulation

### Direct Buffer Access

Ratatui v0.30 provides enhanced buffer manipulation APIs:

```rust
pub fn render_custom_widget(area: Rect, buf: &mut Buffer) {
    // Set text with style
    buf.set_string(
        area.x, 
        area.y, 
        "Hello World", 
        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
    );
    
    // Set individual cells
    buf.get_mut(area.x + 1, area.y + 1)
        .set_symbol("●")
        .set_style(Style::default().fg(Color::Blue));
    
    // Set line with mixed styles
    let spans = vec![
        Span::styled("Warning: ", Style::default().fg(Color::Yellow)),
        Span::raw("This is a test message")
    ];
    buf.set_line(area.x, area.y + 2, Line::from(spans), area.width);
}
```

### Buffer Composition

Efficient buffer composition techniques:

```rust
// Create a sub-buffer for a nested widget
let inner_area = Rect::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2);
let mut inner_buf = Buffer::empty(inner_area);

// Render to the sub-buffer
my_widget.render(inner_area, &mut inner_buf);

// Apply transformations to the sub-buffer
for cell in inner_buf.cells_mut() {
    if cell.symbol() != " " {
        cell.set_style(cell.style().patch(highlight_style));
    }
}

// Merge the sub-buffer into the main buffer
buf.merge(&inner_buf);
```

## FrameExt and Rendering APIs

### Frame and FrameExt

Ratatui v0.30 introduces the `FrameExt` trait for enhanced rendering capabilities:

```rust
pub fn ui(f: &mut Frame) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.size());
    
    // Using FrameExt trait methods
    f.render_widget(Block::default().borders(Borders::ALL).title("Header"), chunks[0]);
    f.render_widget(Paragraph::new("Content"), chunks[1]);
    f.render_stateful_widget(
        List::new(["Item 1", "Item 2", "Item 3"]),
        chunks[2],
        &mut list_state
    );
    
    // Set cursor position
    f.set_cursor(10, 5);
}
```

### Viewport and Scrolling

Advanced viewport management:

```rust
impl<'a> Widget for ScrollableWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Calculate viewport based on content and scroll position
        let content_height = self.content.len();
        let viewport_height = area.height as usize;
        
        let scroll_offset = self.state.scroll_offset
            .min(content_height.saturating_sub(viewport_height));
        
        let visible_content = self.content
            .iter()
            .skip(scroll_offset)
            .take(viewport_height);
        
        // Render visible content
        for (i, line) in visible_content.enumerate() {
            buf.set_string(
                area.x,
                area.y + i as u16,
                line,
                self.style
            );
        }
        
        // Render scrollbar if needed
        if content_height > viewport_height {
            render_scrollbar(area, buf, scroll_offset, content_height, viewport_height);
        }
    }
}
```

## Code Examples

### Basic Text Input Widget

```rust
pub struct TextInput {
    text: String,
    cursor_position: usize,
    style: Style,
}

impl TextInput {
    pub fn new<S: Into<String>>(text: S) -> Self {
        let text = text.into();
        Self {
            cursor_position: text.len(),
            text,
            style: Style::default(),
        }
    }
    
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
    
    // Handle key input
    pub fn handle_key_event(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char(c) => {
                self.text.insert(self.cursor_position, c);
                self.cursor_position += 1;
                true
            },
            KeyCode::Backspace => {
                if self.cursor_position > 0 {
                    self.text.remove(self.cursor_position - 1);
                    self.cursor_position -= 1;
                    true
                } else {
                    false
                }
            },
            KeyCode::Left => {
                if self.cursor_position > 0 {
                    self.cursor_position -= 1;
                    true
                } else {
                    false
                }
            },
            KeyCode::Right => {
                if self.cursor_position < self.text.len() {
                    self.cursor_position += 1;
                    true
                } else {
                    false
                }
            },
            _ => false,
        }
    }
    
    // Get cursor position for terminal
    pub fn cursor_position(&self, x_offset: u16, y_offset: u16) -> (u16, u16) {
        (x_offset + self.cursor_position as u16, y_offset)
    }
}

impl Widget for TextInput {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Create a block for the input
        let block = Block::default()
            .borders(Borders::ALL)
            .style(self.style);
            
        // Calculate inner area
        let inner_area = block.inner(area);
        
        // Render the block
        block.render(area, buf);
        
        // Render the text
        buf.set_string(
            inner_area.x,
            inner_area.y,
            &self.text,
            self.style
        );
    }
}
```

### Multi-line TextareaPrompt Component

```rust
pub struct TextareaPrompt {
    input: String,
    cursor_position: usize,
    cursor_line: usize,
    scroll_offset: usize,
    prompt: String,
    history: CommandHistory,
    history_position: Option<usize>,
    command_tx: Option<UnboundedSender<Action>>,
}

impl Component for TextareaPrompt {
    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Create styled lines with syntax highlighting
        let styled_lines = create_styled_input_lines(&self.input, &self.prompt);
        
        // Create block with styling
        let block = create_command_block(&self.completions);
        
        // Calculate if we need to scroll
        let visible_height = area.height.saturating_sub(2); // Account for borders
        let total_lines = styled_lines.len() as u16;
        let needs_scroll = total_lines > visible_height;
        
        // Adjust scroll offset if needed
        if needs_scroll {
            let (_, cursor_y) = self.cursor_coords();
            let cursor_y = cursor_y as u16;
            
            // Ensure cursor is visible
            if cursor_y < self.scroll_offset as u16 {
                self.scroll_offset = cursor_y as usize;
            } else if cursor_y >= self.scroll_offset as u16 + visible_height {
                self.scroll_offset = (cursor_y - visible_height + 1) as usize;
            }
        }
        
        // Create scrolled lines view
        let displayed_lines = if needs_scroll {
            styled_lines
                .iter()
                .skip(self.scroll_offset)
                .take(visible_height as usize)
                .cloned()
                .collect::<Vec<_>>()
        } else {
            styled_lines
        };
        
        // Create paragraph widget
        let paragraph = Paragraph::new(displayed_lines)
            .block(block)
            .wrap(Wrap { trim: true });
            
        // Render the widget
        frame.render_widget(paragraph, area);
        
        // Set cursor position
        let (cursor_x, cursor_y) = self.cursor_coords();
        if cursor_y >= self.scroll_offset {
            let x = area.x + 1 + cursor_x as u16 + self.prompt.chars().count() as u16;
            let y = area.y + 1 + (cursor_y - self.scroll_offset) as u16;
            frame.set_cursor(x, y);
        }
        
        Ok(())
    }
    
    // Other Component trait methods
    // ...
}
```

## Migration Guide

### From Ratatui 0.29 to 0.30

1. **Update Dependencies**:
   ```toml
   [dependencies]
   ratatui = "0.30.0-alpha.2"  # Main crate (includes widgets)
   # Or for more control:
   ratatui-core = "0.1.0-alpha.3"  # Core types only
   ratatui-widgets = "0.3.0-alpha.2"  # Standard widgets
   ratatui-crossterm = "0.1.0-alpha.2"  # Crossterm backend
   ```

2. **Update Imports**:
   ```rust
   // Before (0.29):
   use ratatui::{
       layout::{Constraint, Direction, Layout, Rect},
       style::{Color, Modifier, Style},
       widgets::{Block, Borders, Paragraph},
       Frame,
   };
   
   // After (0.30):
   use ratatui::prelude::*;  // Includes most common types
   use ratatui::widgets::{Block, Borders, Paragraph};
   ```

3. **Widget Rendering**:
   ```rust
   // Before (0.29):
   frame.render_widget(widget, area);
   
   // After (0.30 - identical API but different implementation):
   frame.render_widget(widget, area);
   ```

4. **Buffer Manipulation**:
   ```rust
   // Before (0.29):
   for x in area.left()..area.right() {
       for y in area.top()..area.bottom() {
           buf.get_mut(x, y).set_style(style);
       }
   }
   
   // After (0.30):
   for x in area.left()..area.right() {
       for y in area.top()..area.bottom() {
           buf.get_mut(x, y).set_style(style);
       }
   }
   // (Identical API, but better performance in many cases)
   ```

5. **Custom Widget Implementation**:
   ```rust
   // Before (0.29):
   impl Widget for MyWidget {
       fn render(self, area: Rect, buf: &mut Buffer);
   }
   
   // After (0.30):
   impl Widget for MyWidget {
       fn render(self, area: Rect, buf: &mut Buffer);
   }
   // (Identical API, but potential differences in Buffer behavior)
   ```

### Other Considerations

1. **Backend Conversion**: Some type conversions between backend types have changed

2. **Theme System**: Enhanced theming capabilities are available

3. **Text Wrapping**: Improved text wrapping APIs

4. **Widget Composition**: More flexible widget composition patterns

5. **Performance**: Many operations are more efficient in v0.30
