# Completion System

## Overview

The Completion System provides tab completion functionality for both internal commands and filesystem paths. It intelligently suggests contextually relevant options based on user input, enhancing usability with a shell-like completion experience.

## API Reference

```rust
/// Get completions for the current command input
pub fn get_completions(command_input: &str) -> Vec<String>;

/// Apply a completion to the current input
pub fn complete_command(command_input: &mut String, completions: &[String]);
```

## Implementation Details

The Completion System uses simple prefix matching for internal commands and filesystem exploration for path completion:

```rust
pub fn get_completions(command_input: &str) -> Vec<String> {
    let input = command_input.trim();

    // First, handle internal commands
    if input.starts_with('/') || input.starts_with(':') {
        let commands = vec![
            "/jobs", "/logs", "/repl", "/help", "/clear", "/quit", ":j", ":l", ":r", ":h",
            ":c", ":q",
        ];

        // Filter commands that start with the current input
        return commands
            .into_iter()
            .filter(|cmd| cmd.starts_with(input))
            .map(|cmd| cmd.to_string())
            .collect();
    }

    // For shell commands, try to get completions from the filesystem
    if !input.is_empty() {
        let words: Vec<&str> = input.split_whitespace().collect();

        // Only try to complete the last word
        if let Some(last_word) = words.last() {
            let mut completions = Vec::new();

            // Try to complete files in the current directory
            if last_word.contains('/') || !last_word.starts_with('-') {
                let base_dir = if last_word.contains('/') {
                    std::path::Path::new(last_word)
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|| ".".to_string())
                } else {
                    ".".to_string()
                };

                let file_prefix = std::path::Path::new(last_word)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| last_word.to_string());

                // Read directory and filter matching entries
                if let Ok(entries) = std::fs::read_dir(&base_dir) {
                    for entry in entries.flatten() {
                        if let Some(name) = entry.file_name().to_str() {
                            if name.starts_with(&file_prefix) {
                                let path = if base_dir == "." {
                                    name.to_string()
                                } else {
                                    format!("{}/{}", base_dir, name)
                                };

                                // Add trailing slash for directories
                                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                                    completions.push(format!("{}/", path));
                                } else {
                                    completions.push(path);
                                }
                            }
                        }
                    }
                }
            }

            // If we have completions, replace the last word with them
            if !completions.is_empty() {
                return completions
                    .into_iter()
                    .map(|completion| {
                        let mut result = words[..words.len() - 1].join(" ");
                        if !result.is_empty() {
                            result.push(' ');
                        }
                        result.push_str(&completion);
                        result
                    })
                    .collect();
            }
        }
    }

    // No completions found
    Vec::new()
}

pub fn complete_command(command_input: &mut String, completions: &[String]) {
    if let Some(completion) = completions.first() {
        *command_input = completion.to_string();
    }
}
```

## Completion Types

The Completion System supports several types of completions:

1. **Internal Commands**:
   - Commands starting with `/` or `:`
   - Examples: `/jobs`, `/logs`, `/help`, `:q`

2. **File System Paths**:
   - Local files and directories
   - Adds trailing slash (`/`) for directories
   - Supports relative and absolute paths

3. **Path Component Completion**:
   - Completes individual components of a path
   - Preserves earlier parts of the command

## Usage Example

```rust
// Get completions for a command
let input = "ls -l /usr/lo";
let completions = get_completions(input);

// Display completions in UI
let block = Block::default()
    .borders(Borders::ALL)
    .title(Span::styled(
        completions.join(" | "), 
        Style::default().fg(DraculaTheme::PURPLE)
    ));

// Apply completion when Tab is pressed
if key.code == KeyCode::Tab {
    complete_command(&mut app.input, &app.completions);
    
    // Clear completions and get new ones based on updated input
    app.completions.clear();
    app.completions = get_completions(&app.input);
}

// Display completions in command block title
let command_block = create_command_block(&app.completions);

// Render command input with completions
f.render_widget(
    Paragraph::new(input_lines)
        .block(command_block)
        .wrap(Wrap { trim: true }),
    command_area
);
```

## Integration Points

The Completion System integrates with:

1. **Command Input**: Provides completion suggestions for user input
2. **UI Rendering**: Displays completion options in the command block
3. **Event Handling**: Responds to Tab key presses
4. **Shell Integration**: Completes paths for shell commands
5. **File System**: Reads directory contents for path completion

## Expansion Opportunities

The current implementation could be extended with:

1. **Command Parameter Completion**: Complete options for specific commands
2. **History-Based Completion**: Suggest completions based on command history
3. **Fuzzy Matching**: Allow approximate matches for more flexible completion
4. **Context-Aware Completion**: Provide different completions based on command context

## Performance Considerations

1. **Lazy Evaluation**: Completions are only calculated when needed
2. **Focused Scope**: Only completes the last word of multi-word commands
3. **Early Returns**: Uses targeted checks to avoid unnecessary processing
4. **Local Filesystem**: Only explores the relevant directory for path completion
