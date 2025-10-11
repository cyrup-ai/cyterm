use ratatui::style::Style;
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Normal mode
    Normal,
    /// Insert mode
    Insert,
    /// Home view mode
    Home,
    /// Command entry mode
    Command,
    /// Jobs view mode
    Jobs,
}

impl Default for Mode {
    fn default() -> Self {
        Self::Normal
    }
}
