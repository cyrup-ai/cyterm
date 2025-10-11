# Command Handler

## Overview

The Command Handler component processes commands entered by the user, distinguishing between built-in commands and external shell commands. It manages the output display, history tracking, and view switching based on command execution.

## API Reference

```rust
/// Process built-in slash commands
pub fn process_slash_command(
    command: &str,
    entries: &mut Vec<HistoryEntry>, 
    job_history: &mut std::collections::VecDeque<JobInfo>,
    command_history: &mut Vec<String>,
) -> CommandResult;

/// Add an entry to the command history 
pub fn add_entry(
    entries: &mut Vec<HistoryEntry>,
    command: String,
    output: String,
    status: String,
);

/// Results of command processing
pub enum CommandResult {
    /// Command was handled internally
    CommandHandled,
    /// Command should be passed to the shell
    NotHandled,
    /// Switch to a different view
    SwitchView { tab: usize, unified: bool },
    /// Quit the application
    Quit,
}
```

## Implementation Details

The Command Handler implements command processing with built-in command support:

```rust
pub fn process_slash_command(
    command: &str,
    entries: &mut Vec<HistoryEntry>, 
    job_history: &mut std::collections::VecDeque<JobInfo>,
    command_history: &mut Vec<String>,
) -> CommandResult {
    match command {
        "/jobs" | ":j" => {
            // Switch to jobs view
            CommandResult::SwitchView { tab: 0, unified: false }
        }
        "/logs" | ":l" => {
            // Switch to logs view
            CommandResult::SwitchView { tab: 1, unified: false }
        }
        "/repl" | ":r" => {
            // Switch to REPL view
            CommandResult::SwitchView { tab: 0, unified: true }
        }
        "/help" | ":h" => {
            // Create a help entry with instructions
            let help_text = "\
CyRun Help:
-----------
/jobs or :j  - Switch to jobs view (tab mode)
/logs or :l  - Switch to logs view (tab mode)
/repl or :r  - Switch to REPL view (scrolling history)
/help or :h  - Show this help message
/clear or :c - Clear command history
/quit or :q  - Exit application

Navigation:
- Tab to switch between views in tab mode
- Up/Down to navigate entries or command history
- Ctrl+Up/Down to scroll history
- PageUp/PageDown for faster scrolling
- Tab to complete commands
- Ctrl+C or Ctrl+Q to quit
";

            // Add as entry
            entries.push(HistoryEntry {
                command: "help".to_string(),
                output: help_text.to_string(),
                status: "Completed".to_string(),
                highlighted_output: None,
            });

            // Record job
            job_history.push_front(JobInfo {
                id: format!("{}", SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()),
                command: "help".to_string(),
                status: "Completed".to_string(),
                started_at: SystemTime::now(),
            });

            CommandResult::CommandHandled
        }
        "/clear" | ":c" => {
            // Clear command history
            entries.clear();
            CommandResult::CommandHandled
        }
        "/quit" | ":q" => {
            // Exit application
            CommandResult::Quit
        }
        _ => {
            // Not a special command
            CommandResult::NotHandled
        }
    }
}

pub fn add_entry(
    entries: &mut Vec<HistoryEntry>,
    command: String,
    output: String,
    status: String,
) {
    // Extract language from command for syntax highlighting
    let cmd_parts: Vec<&str> = command.split_whitespace().collect();
    let lang = if cmd_parts.len() > 1 {
        // Try to detect language from command output
        if cmd_parts[0] == "cat" || cmd_parts[0] == "less" || cmd_parts[0] == "more" {
            highlighting::get_syntax_for_file(cmd_parts[1])
        } else {
            None
        }
    } else {
        None
    };

    // Apply syntax highlighting if a language was detected
    let highlighted = highlighting::highlight_text(&output, lang);

    entries.push(HistoryEntry {
        command,
        output,
        status,
        highlighted_output: highlighted,
    });
}
```

## Built-in Commands

The Command Handler supports several built-in commands:

| Command | Alias | Description |
|---------|-------|-------------|
| `/jobs` | `:j`  | Switch to jobs view in tab mode |
| `/logs` | `:l`  | Switch to logs view in tab mode |
| `/repl` | `:r`  | Switch to REPL view with scrolling history |
| `/help` | `:h`  | Display help information |
| `/clear` | `:c` | Clear command history |
| `/quit` | `:q`  | Exit the application |

## Command Result Handling

The `CommandResult` enum allows the handler to communicate different outcomes:

```rust
pub enum CommandResult {
    /// Command was handled internally
    CommandHandled,
    /// Command should be passed to the shell
    NotHandled,
    /// Switch to a different view
    SwitchView { tab: usize, unified: bool },
    /// Quit the application
    Quit,
}
```

This enum is used to determine how the application should respond to a command:

1. **CommandHandled**: The command was processed internally, no further action needed
2. **NotHandled**: The command should be passed to the shell for execution
3. **SwitchView**: The application should switch to a specific view (tab or unified)
4. **Quit**: The application should exit

## Syntax Highlighting for Output

The Command Handler integrates with the Syntax Highlighter to enhance command output:

```rust
// Try to detect language from command output
if cmd_parts[0] == "cat" || cmd_parts[0] == "less" || cmd_parts[0] == "more" {
    highlighting::get_syntax_for_file(cmd_parts[1])
} else {
    None
}

// Apply syntax highlighting if a language was detected
let highlighted = highlighting::highlight_text(&output, lang);
```

This provides automatic syntax highlighting for commands like `cat example.rs`, enhancing the readability of code displayed in the output.

## Usage Example

```rust
// Process a command
fn process_command(&mut self, command: &str) {
    // First check if it's a built-in command
    match process_slash_command(
        command,
        &mut self.entries,
        &mut self.job_history,
        &mut self.command_history
    ) {
        CommandResult::CommandHandled => {
            // Command was handled internally, nothing more to do
            self.command_history.push(command.to_string());
        }
        CommandResult::NotHandled => {
            // Execute as shell command
            let args: Vec<&str> = command.split_whitespace().collect();
            self.command_history.push(command.to_string());
            execute_command(&args, self.tx.clone());
        }
        CommandResult::SwitchView { tab, unified } => {
            // Switch view
            self.tab_index = tab;
            self.unified_mode = unified;
            self.command_history.push(command.to_string());
        }
        CommandResult::Quit => {
            // Exit application
            self.running = false;
        }
    }
}
```

## Integration Points

The Command Handler component integrates with:

1. **Command History**: Maintains history of executed commands
2. **Syntax Highlighting**: Enhances output with syntax highlighting
3. **Job Management**: Records command execution as jobs
4. **Shell Integration**: Delegates non-built-in commands to the shell
5. **View Management**: Controls switching between different UI views
