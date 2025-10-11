use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use vt100::Screen;

// Re-export executor types
pub use crate::executor::JobInfo;

/// History entry for the REPL view
pub struct HistoryEntry {
    pub command: String,
    pub output: String,
    pub status: String,
    pub highlighted_output: Option<Vec<Vec<(Style, String)>>>,
    pub screen: Option<Screen>,
}

// Manual Clone implementation since Screen doesn't implement Clone
impl Clone for HistoryEntry {
    fn clone(&self) -> Self {
        Self {
            command: self.command.clone(),
            output: self.output.clone(),
            status: self.status.clone(),
            highlighted_output: self.highlighted_output.clone(),
            screen: None, // Screen doesn't implement Clone, so we set to None
        }
    }
}

/// Component mode for UI styling
#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    /// Home view mode
    #[default]
    Home,
    /// Command entry mode
    Command,
    /// Jobs view mode
    Jobs,
}

/// Completions for the command prompt with cycling support
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    pub items: Vec<String>,
    pub selected: usize,
}

impl Default for Completions {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected: 0,
        }
    }
}

impl Completions {
    /// Check if there are any completion items
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Get the currently selected completion
    pub fn current(&self) -> Option<&String> {
        self.items.get(self.selected)
    }

    /// Move to the next completion (cycles back to start)
    pub fn next(&mut self) {
        if !self.items.is_empty() {
            self.selected = (self.selected + 1) % self.items.len();
        }
    }

    /// Move to the previous completion (cycles to end)
    pub fn prev(&mut self) {
        if !self.items.is_empty() {
            self.selected = if self.selected == 0 {
                self.items.len() - 1
            } else {
                self.selected - 1
            };
        }
    }
}
