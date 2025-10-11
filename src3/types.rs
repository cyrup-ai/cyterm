use color_eyre::Result;
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Home,
    Command,
    Jobs,
}

/// Information about a job in the job view
#[derive(Clone, Debug, PartialEq)]
pub struct JobInfo {
    pub id: String,
    pub label: String,
    pub command: String,
    pub status: String,
    pub output: String,
    pub start_time: Instant,
}

/// History entry for command outputs
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    pub command: String,
    pub output: String,
    pub status: String,
    pub highlighted_output: Option<Vec<Vec<(Style, String)>>>,
}

/// Command history with navigation functionality
#[derive(Clone, Debug)]
pub struct CommandHistory {
    pub items: Vec<String>,
    pub max_size: usize,
    pub position: Option<usize>,
    pub saved_input: Option<String>,
}

impl CommandHistory {
    pub fn new(max_size: usize) -> Self {
        Self {
            items: Vec::new(),
            max_size,
            position: None,
            saved_input: None,
        }
    }

    /// Add a command to history
    pub fn add(&mut self, command: String) {
        // Only add non-empty commands that are different from the last command
        if !command.trim().is_empty()
            && (self.items.is_empty() || self.items.last().unwrap() != &command)
        {
            // If we've reached max size, remove oldest entry
            if self.items.len() >= self.max_size {
                self.items.remove(0);
            }
            self.items.push(command);
        }
        self.position = None;
        self.saved_input = None;
    }

    /// Navigate backward in history
    pub fn previous(&mut self, current_input: &mut String) {
        if self.items.is_empty() {
            return;
        }

        // First time navigating, save current input
        if self.position.is_none() {
            self.saved_input = Some(current_input.clone());
            self.position = Some(self.items.len() - 1);
            *current_input = self.items[self.position.unwrap()].clone();
            return;
        }

        // Already navigating, continue if possible
        if let Some(pos) = self.position {
            if pos > 0 {
                self.position = Some(pos - 1);
                *current_input = self.items[pos - 1].clone();
            } else {
                *current_input = self.items[pos].clone();
            }
        }
    }

    /// Navigate forward in history
    pub fn next(&mut self, current_input: &mut String) {
        if self.items.is_empty() || self.position.is_none() {
            return;
        }

        let pos = self.position.unwrap();
        if pos < self.items.len() - 1 {
            self.position = Some(pos + 1);
            *current_input = self.items[pos + 1].clone();
        } else {
            // At the end of history, return to saved input
            self.position = None;
            if let Some(saved) = &self.saved_input {
                *current_input = saved.clone();
            }
        }
    }

    /// Reset history navigation
    pub fn reset_position(&mut self) {
        self.position = None;
        self.saved_input = None;
    }
}

/// Cursor position in the text area
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub x: usize,
    pub y: usize,
}

impl Default for Cursor {
    fn default() -> Self {
        Self { x: 0, y: 0 }
    }
}

/// Completions for the command prompt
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
