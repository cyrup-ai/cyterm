use color_eyre::Result;
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
};

/// Command history management for the App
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

    /// Get the history file path
    pub fn history_file_path() -> Result<PathBuf> {
        let mut path = dirs_next::home_dir()
            .ok_or_else(|| color_eyre::eyre::eyre!("Could not locate home directory"))?;
        path.push(".cyrun_history");
        Ok(path)
    }

    /// Load command history from file
    pub fn load(&mut self) -> Result<()> {
        let path = Self::history_file_path()?;

        // If the file doesn't exist, that's ok
        if !path.exists() {
            return Ok(());
        }

        let mut file = fs::File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        // Parse the file - each line is a command
        self.items = contents
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.to_string())
            .take(self.max_size)
            .collect();

        Ok(())
    }

    /// Save command history to file
    pub fn save(&self) -> Result<()> {
        let path = Self::history_file_path()?;
        let mut file = fs::File::create(path)?;

        // Join commands with newlines and write to file
        let history_str = self.items.join("\n");
        file.write_all(history_str.as_bytes())?;

        Ok(())
    }

    /// Add a command to history
    pub fn add(&mut self, command: String) {
        // Check if the command is already in history (to avoid duplicates)
        if self.items.is_empty() || self.items.last().unwrap() != &command {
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
