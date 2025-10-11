use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    action::Action,
    config::Config,
    types::HistoryEntry,
};

mod output_rendering;
mod rendering;
mod scrolling;

use rendering::Renderer;
use scrolling::ScrollManager;

/// Unified view component showing command history with outputs
///
/// Displays a scrollable list of command executions with their outputs,
/// using PseudoTerminal for rich terminal rendering when available.
pub struct UnifiedView {
    config: Config,
    action_tx: Option<UnboundedSender<Action>>,

    /// History entries (command + output)
    pub entries: Vec<HistoryEntry>,

    /// Scroll state management
    scroll_manager: ScrollManager,
}

impl Default for UnifiedView {
    fn default() -> Self {
        Self {
            config: Config::default(),
            action_tx: None,
            entries: Vec::with_capacity(1000),
            scroll_manager: ScrollManager::new(),
        }
    }
}

impl UnifiedView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a new history entry and auto-scroll to bottom
    pub fn add_entry(&mut self, entry: HistoryEntry) {
        self.entries.push(entry);
        self.scroll_manager
            .auto_scroll_to_bottom(self.entries.len(), 10);
    }

    /// Clear all history entries and reset scroll
    pub fn clear_entries(&mut self) {
        self.entries.clear();
        self.scroll_manager.reset();
    }

    /// Get current scroll position (for external access if needed)
    pub fn scroll_position(&self) -> usize {
        self.scroll_manager.position
    }
}

impl super::Component for UnifiedView {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        match action {
            Action::ScrollUp => {
                self.scroll_manager.scroll_up();
            }
            Action::ScrollDown => {
                self.scroll_manager.scroll_down();
            }
            Action::Clear => {
                self.clear_entries();
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        if self.entries.is_empty() {
            let history_block =
                Block::default().style(Style::default().bg(ratatui::style::Color::Black));
            frame.render_widget(history_block, area);
            return Ok(());
        }

        // Calculate effective scroll position
        let total_entries = self.entries.len();
        let entries_to_show = std::cmp::min(total_entries, area.height as usize);
        let effective_scroll = self
            .scroll_manager
            .effective_position(total_entries, entries_to_show);

        // Render all entries
        Renderer::render_entries(frame, area, &self.entries, effective_scroll, &self.config)?;

        // Render scrollbar
        Renderer::render_scrollbar(frame, area, total_entries, effective_scroll);

        Ok(())
    }

    crate::impl_component_as_any!(UnifiedView);
}
