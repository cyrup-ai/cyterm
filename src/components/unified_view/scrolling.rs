use crate::types::HistoryEntry;

/// Manages scroll position and navigation for the unified view
pub struct ScrollManager {
    pub position: usize,
}

impl Default for ScrollManager {
    fn default() -> Self {
        Self { position: 0 }
    }
}

impl ScrollManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Scroll up by one position
    #[inline]
    pub fn scroll_up(&mut self) {
        self.position = self.position.saturating_sub(1);
    }

    /// Scroll down by one position
    #[inline]
    pub fn scroll_down(&mut self) {
        self.position = self.position.saturating_add(1);
    }

    /// Reset scroll position to top
    #[inline]
    pub fn reset(&mut self) {
        self.position = 0;
    }

    /// Auto-scroll to bottom when new entries are added
    /// Ensures the last entries are visible when content grows
    #[inline]
    pub fn auto_scroll_to_bottom(&mut self, entry_count: usize, visible_lines: usize) {
        if entry_count > visible_lines {
            self.position = entry_count.saturating_sub(visible_lines);
        }
    }

    /// Calculate effective scroll position clamped to valid range
    /// Prevents scrolling beyond available content
    #[inline]
    pub fn effective_position(&self, total_entries: usize, visible_entries: usize) -> usize {
        if total_entries > visible_entries {
            self.position.min(total_entries - visible_entries)
        } else {
            0
        }
    }

    /// Get the entries slice that should be visible based on scroll position
    pub fn visible_entries<'a>(
        &self,
        entries: &'a [HistoryEntry],
        max_visible: usize,
    ) -> &'a [HistoryEntry] {
        let total = entries.len();
        if total == 0 {
            return &[];
        }

        let effective_scroll = self.effective_position(total, max_visible);
        &entries[effective_scroll..]
    }
}
