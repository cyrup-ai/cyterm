use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;
use vt100::Screen;

//═══════════════════════════════════════════════════════════════════════════
// UI MODE
//═══════════════════════════════════════════════════════════════════════════

/// Component mode for UI styling and key bindings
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

//═══════════════════════════════════════════════════════════════════════════
// JOB TYPES
//═══════════════════════════════════════════════════════════════════════════

/// Status of a running job
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    /// Job is currently running
    Running,
    /// Job completed successfully
    Completed,
    /// Job failed with an error
    Failed,
    /// Job was cancelled by the user
    Cancelled,
}

impl JobStatus {
    /// Whether the job is still running
    pub fn is_running(&self) -> bool {
        matches!(self, JobStatus::Running)
    }
}

impl std::fmt::Display for JobStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobStatus::Running => write!(f, "Running"),
            JobStatus::Completed => write!(f, "Completed"),
            JobStatus::Failed => write!(f, "Failed"),
            JobStatus::Cancelled => write!(f, "Cancelled"),
        }
    }
}

/// Information about a single background job
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobInfo {
    /// Unique identifier for the job
    pub id: String,
    /// The command that was executed
    pub command: String,
    /// When the job was started
    pub start_time: SystemTime,
    /// When the job completed, if it has
    pub end_time: Option<SystemTime>,
    /// Current status of the job
    pub status: JobStatus,
    /// Output text from the job
    pub output: String,
    /// A display label for the job
    pub label: String,
    /// Current terminal screen state (not serialized)
    #[serde(skip)]
    pub current_screen: Option<Screen>,
}

// Manual PartialEq implementation to handle Screen which doesn't implement PartialEq
impl PartialEq for JobInfo {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.command == other.command
            && self.start_time == other.start_time
            && self.end_time == other.end_time
            && self.status == other.status
            && self.output == other.output
            && self.label == other.label
        // Ignore current_screen for comparison
    }
}

// Manually implement Eq since vt100::Screen doesn't implement Eq
impl Eq for JobInfo {}

impl JobInfo {
    /// Create a new job info for a command
    pub fn new(command: String) -> Self {
        use uuid::Uuid;
        Self {
            id: Uuid::new_v4().to_string(),
            command: command.clone(),
            start_time: SystemTime::now(),
            end_time: None,
            status: JobStatus::Running,
            current_screen: None,
            output: String::new(),
            label: command,
        }
    }

    /// Mark the job as completed
    pub fn complete(&mut self, success: bool) {
        self.status = if success {
            JobStatus::Completed
        } else {
            JobStatus::Failed
        };
        self.end_time = Some(SystemTime::now());
        self.current_screen = None;
    }

    /// Mark the job as cancelled
    pub fn cancel(&mut self) {
        self.status = JobStatus::Cancelled;
        self.end_time = Some(SystemTime::now());
        self.current_screen = None;
    }
}

//═══════════════════════════════════════════════════════════════════════════
// HISTORY TYPES
//═══════════════════════════════════════════════════════════════════════════

/// History entry for the REPL view
#[derive(Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub command: String,
    pub output: String,
    pub status: String,
    #[serde(skip)]
    pub highlighted_output: Option<Vec<Vec<(Style, String)>>>,
    #[serde(skip)]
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

/// Command history management for the App
#[derive(Debug, Clone)]
pub struct CommandHistory {
    pub items: Vec<String>,
    pub index: Option<usize>,
    pub max_size: usize,
}

impl CommandHistory {
    pub fn new(max_size: usize) -> Self {
        Self {
            items: Vec::with_capacity(max_size),
            index: None,
            max_size,
        }
    }

    /// Add a command to history
    pub fn add(&mut self, command: String) {
        // Check if the command is already in history (to avoid duplicates)
        let should_add = match self.items.last() {
            None => true,
            Some(last) => last != &command,
        };

        if should_add {
            // If we're at capacity, remove the oldest entry
            if self.items.len() >= self.max_size {
                self.items.remove(0);
            }

            // Add the new command to history
            self.items.push(command);
        } else {
            // If the command is the same as the last one, move it to the end to make it the most recent
            let last_index = self.items.len() - 1;
            self.items.swap_remove(last_index);
            self.items.push(command);
        }

        // Reset history index when adding a new command
        self.index = None;
    }

    /// Move to previous command in history
    pub fn previous(&mut self, current_input: &mut String) {
        if self.items.is_empty() {
            return;
        }

        if let Some(i) = self.index {
            if i > 0 {
                self.index = Some(i - 1);
            }
        } else {
            self.index = Some(self.items.len() - 1);
        }

        if let Some(i) = self.index {
            *current_input = self.items[i].clone();
        }
    }

    /// Move to next command in history
    pub fn next(&mut self, current_input: &mut String) {
        if self.items.is_empty() {
            return;
        }

        if let Some(i) = self.index {
            if i < self.items.len() - 1 {
                self.index = Some(i + 1);
                *current_input = self.items[i + 1].clone();
            } else {
                self.index = None;
                current_input.clear();
            }
        }
    }
}

//═══════════════════════════════════════════════════════════════════════════
// COMPLETION TYPES
//═══════════════════════════════════════════════════════════════════════════

/// Tab completion results with cycling support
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
