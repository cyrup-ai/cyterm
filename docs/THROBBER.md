# Throbber

## Overview

The Throbber component provides an animated loading indicator for displaying ongoing activity in the terminal UI. It implements the modern ratatui Widget trait with proper state separation, rendering directly to the buffer with clean, efficient animation handling.

## API Reference

```rust
// Stateless widget implementation (following ratatui patterns)
pub struct Throbber<'a> {
    // Symbol set to use for animation
    symbols: Cow<'a, [&'a str]>,
    // Speed of animation
    speed_ms: u64,
    // Style to apply to the throbber
    style: Style,
    // Optional block to wrap the throbber
    block: Option<Block<'a>>,
    // Optional label to display next to throbber
    label: Option<Line<'a>>,
}

// Separate state for the animation
pub struct ThrobberState {
    // Current frame index
    current_frame: usize,
    // Last update time
    last_update: Instant,
    // Whether the throbber is active
    active: bool,
}

impl<'a> Throbber<'a> {
    // Create a new throbber with default symbols
    pub fn new() -> Self;
    
    // Set custom animation symbols
    pub fn symbols(mut self, symbols: impl Into<Cow<'a, [&'a str]>>) -> Self;
    
    // Set animation speed in milliseconds
    pub fn speed(mut self, speed_ms: u64) -> Self;
    
    // Set throbber style
    pub fn style(mut self, style: Style) -> Self;
    
    // Add a block around the throbber
    pub fn block(mut self, block: Block<'a>) -> Self;
    
    // Add a label next to the throbber
    pub fn label(mut self, label: impl Into<Line<'a>>) -> Self;
}

impl<'a> Widget for Throbber<'a> {
    fn render(self, area: Rect, buf: &mut Buffer);
}

impl<'a> StatefulWidget for Throbber<'a> {
    type State = ThrobberState;
    
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State);
}

impl ThrobberState {
    // Create a new state
    pub fn new() -> Self;
    
    // Start animation
    pub fn start(&mut self);
    
    // Stop animation
    pub fn stop(&mut self);
    
    // Update animation state based on elapsed time
    pub fn tick(&mut self, symbols_len: usize);
    
    // Check if throbber is active
    pub fn is_active(&self) -> bool;
}
```

## Implementation Details

The Throbber maintains an internal state for animation and updates it based on timing:

```rust
impl Throbber {
    pub fn update(&mut self) {
        if !self.active {
            return;
        }
        
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_update);
        
        if elapsed >= self.speed {
            self.current_frame = (self.current_frame + 1) % self.frames.len();
            self.last_update = now;
        }
    }
}

impl Widget for Throbber {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.active || self.frames.is_empty() {
            return;
        }
        
        let frame = &self.frames[self.current_frame];
        
        // Center the throbber in the area
        let x = area.x + area.width.saturating_sub(frame.width() as u16) / 2;
        let y = area.y + area.height / 2;
        
        // Render the current frame
        if y < area.bottom() && x < area.right() {
            buf.set_string(x, y, frame, Style::default());
        }
    }
}
```

## Usage Example

```rust
// Create throbber
let mut throbber = Throbber::new()
    .with_speed(Duration::from_millis(100));

// Start throbber when operation begins
throbber.start();

// Update throbber in event loop
throbber.update();

// Render throbber
f.render_widget(throbber.clone(), throbber_area);

// Stop throbber when operation completes
throbber.stop();
```

## Throbber Styles

The Throbber component includes several predefined animation styles:

1. **Dots**: `⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏`
2. **Line**: `- \\ | /`
3. **Bounce**: `⠂ ⠆ ⠒ ⠲ ⠴ ⠤ ⠤ ⠴ ⠲ ⠒ ⠆ ⠂`
4. **Bar**: `▉ ▊ ▋ ▌ ▍ ▎ ▏ ▎ ▍ ▌ ▋ ▊ ▉`

Custom styles can be created by providing a vector of strings for animation frames.

## Integration Points

The Throbber component integrates with:

1. **Process Manager**: Indicates running processes
2. **UI Rendering**: Animated status indicator
3. **Application State**: Reflects ongoing operations
4. **Event Loop**: Updates animation frames based on timing

## Performance Considerations

1. **Frame Rate Control**: Animation speed is controlled to minimize CPU usage
2. **Render Optimization**: Only renders when active
3. **Minimal Footprint**: Uses small characters that don't consume much screen space
