# CommandHistory Component

This document details the implementation of the CommandHistory component for ratatui v0.30.0-alpha.2, which manages command history for terminal applications with persistence support.

## Table of Contents

1. [Overview](#overview)
2. [API Reference](#api-reference)
3. [Implementation Details](#implementation-details)
4. [Integration Examples](#integration-examples)
5. [Compatibility Notes](#compatibility-notes)

## Overview

CommandHistory provides a robust solution for managing command history in terminal applications. It follows the "Hidden Box/Pin" pattern for async operations, presenting a synchronous interface while handling persistence operations asynchronously.

```ascii
┌───────────────────┐     ┌────────────────────┐
│   CommandHistory  │─────│    TextareaPrompt  │
└───────────────────┘     └────────────────────┘
         │                          
         ▼                         
┌───────────────────┐              
│   File Storage    │              
│    (Async I/O)    │              
└───────────────────┘              
```

### Key Features

- Modern implementation following the StatefulWidget pattern
- In-memory storage of command history with configurable size limit
- Persistent storage to disk using the "Hidden Box/Pin" pattern for async operations
- History navigation with proper cursor position tracking
- Duplicate command elimination with smart filtering
- Thread-safe implementation using tokio channels and task spawning

## API Reference

### Creating a CommandHistory

```rust
use crate::widgets::command_history::{CommandHistory, CommandHistoryState};

// Create the widget with default settings
let history_widget = CommandHistory::default();

// Create a state with default settings (max 100 entries)
let mut history_state = CommandHistoryState::default();

// Create a state with custom max size
let mut history_state = CommandHistoryState::new(1000);
history.load().expect("Failed to load history");
```

### Core Methods

```rust
// Add a command to history
pub fn add(&mut self, command: String);

// Get a command by index
pub fn get(&self, index: usize) -> Option<&String>;

// Load history from disk (async operation)
pub async fn load_async(&mut self) -> io::Result<()>;
pub fn load(&mut self) -> io::Result<()>; // Synchronous wrapper

// Save history to disk (async operation)
pub async fn save_async(&self) -> io::Result<()>;
pub fn save(&self) -> io::Result<()>; // Synchronous wrapper

// Get the history file path
pub fn history_file_path() -> io::Result<PathBuf>;

// Get history length
pub fn len(&self) -> usize;
```

### Navigation Methods

```rust
// Navigate to previous command in history
pub fn previous(&mut self, current_input: &mut String) -> bool;

// Navigate to next command in history
pub fn next(&mut self, current_input: &mut String) -> bool;

// Reset navigation position
pub fn reset_position(&mut self);

// Current position in history
pub fn position(&self) -> Option<usize>;
```

## Implementation Details

### State Management

The CommandHistory maintains several state variables:

```rust
pub struct CommandHistory {
    // Command storage
    pub items: Vec<String>,
    
    // Current position when navigating (None when not navigating)
    pub index: Option<usize>,
    
    // Maximum number of commands to store
    pub max_size: usize,
    
    // Temporary storage for current input when navigating
    current_input_cache: Option<String>,
}
```

### Persistence with the Hidden Box/Pin Pattern

Following project conventions, CommandHistory implements async operations using the "Hidden Box/Pin" pattern:

```rust
/// Save command history to file
pub fn save(&self) -> io::Result<()> {
    // Synchronous interface
    let runtime = tokio::runtime::Handle::current();
    runtime.block_on(self.save_async())
}

/// Async implementation of save
async fn save_async(&self) -> io::Result<()> {
    let path = Self::history_file_path()?;
    let contents = self.items.join("\n");
    
    // Async file operations
    tokio::fs::write(path, contents).await
}
```

### History Navigation Logic

The component implements intelligent history navigation:

```rust
pub fn previous(&mut self, current_input: &mut String) -> bool {
    // If this is the first time navigating, save the current input
    if self.index.is_none() {
        self.current_input_cache = Some(current_input.clone());
    }
    
    let current_pos = self.index.unwrap_or(self.items.len());
    if current_pos > 0 {
        let new_pos = current_pos - 1;
        if let Some(cmd) = self.items.get(new_pos) {
            *current_input = cmd.clone();
            self.index = Some(new_pos);
            return true;
        }
    }
    false
}

pub fn next(&mut self, current_input: &mut String) -> bool {
    if let Some(current_pos) = self.index {
        if current_pos < self.items.len() - 1 {
            // Move to next item in history
            let new_pos = current_pos + 1;
            if let Some(cmd) = self.items.get(new_pos) {
                *current_input = cmd.clone();
                self.index = Some(new_pos);
                return true;
            }
        } else {
            // Restore original input when reaching the end
            if let Some(original) = self.current_input_cache.take() {
                *current_input = original;
            } else {
                current_input.clear();
            }
            self.index = None;
            return true;
        }
    }
    false
}
```

## Integration Examples

### Basic Usage with TextareaPrompt

```rust
use crate::components::TextareaPrompt;
use crate::types::CommandHistory;

// Create a history component
let mut history = CommandHistory::new(1000);

// Load history at application startup
if let Err(e) = history.load() {
    eprintln!("Failed to load command history: {}", e);
}

// Create textarea with history
let mut textarea = TextareaPrompt::default();
textarea.set_history(history);

// When exiting application, save history
if let Err(e) = textarea.history().save() {
    eprintln!("Failed to save command history: {}", e);
}
```

### Advanced Integration with Async Operations

```rust
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

// Create channels for command history updates
let (history_tx, mut history_rx) = mpsc::unbounded_channel::<String>();

// Set up background task for history persistence
tokio::spawn(async move {
    let mut history = CommandHistory::new(1000);
    if let Err(e) = history.load().await {
        eprintln!("Failed to load history: {}", e);
    }
    
    while let Some(cmd) = history_rx.recv().await {
        history.add(cmd);
        
        // Periodically save history (could be optimized)
        if let Err(e) = history.save().await {
            eprintln!("Failed to save history: {}", e);
        }
    }
});

// In the application, send commands to the history task
if let Some(cmd) = textarea.execute_command() {
    if let Err(_) = history_tx.send(cmd.clone()) {
        eprintln!("Failed to send command to history task");
    }
    // Process command...
}
```

## Compatibility Notes

### ratatui v0.30 Integration

While CommandHistory doesn't directly depend on ratatui, it's designed to complement components that do. Key integration points:

1. **Thread Safety**: Uses tokio for async operations, compatible with ratatui applications using async runtimes

2. **Memory Efficiency**: Optimized for minimal memory usage, allowing more memory for rendering in complex UIs

3. **Performance**: Async disk operations ensure UI responsiveness isn't affected by I/O operations

### Upgrading from Previous Versions

When upgrading from previous versions, consider these changes:

1. **Async Support**: New async methods for loading/saving, providing better performance

2. **Error Handling**: Improved error reporting for persistence operations

3. **Navigation Logic**: Enhanced navigation with input caching for better UX

### Future Enhancements

Potential future enhancements to consider:

1. **Search Capability**: Add functionality to search through history

2. **Categorization**: Group commands by type or context

3. **Syncing**: Support for syncing history across multiple instances or devices

4. **Analytics**: Track command usage patterns for optimization
