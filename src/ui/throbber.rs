use ratatui::style::Style;
use ratatui::text::Span;
use std::time::{Duration, Instant};

use super::DraculaTheme;

/// A simple throbber (spinner) widget for indicating ongoing processes
pub struct Throbber {
    frames: Vec<&'static str>,
    current_frame: usize,
    interval: Duration,
    last_update: Instant,
    style: Style,
}

impl Throbber {
    /// Create a new throbber with default settings
    pub fn new() -> Self {
        Self {
            frames: vec!["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"],
            current_frame: 0,
            interval: Duration::from_millis(100),
            last_update: Instant::now(),
            style: Style::default().fg(DraculaTheme::YELLOW),
        }
    }

    /// Set the style for the throbber
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// Get the current frame of the throbber
    pub fn current_frame(&mut self) -> Span<'static> {
        // Update frame if enough time has passed
        if self.last_update.elapsed() >= self.interval {
            self.current_frame = (self.current_frame + 1) % self.frames.len();
            self.last_update = Instant::now();
        }

        Span::styled(self.frames[self.current_frame], self.style)
    }
}
