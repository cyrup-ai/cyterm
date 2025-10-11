# Executor Module

A simple, robust command execution system for running shell commands and capturing their output.

## Features

- Platform-independent shell command execution
- Clean async interface with hidden implementation details
- Proper error handling and logging with tracing
- Channel-based communication for command output
- UUID-based job tracking

## Usage

```rust
use crate::executor::execute_command;
use tokio::sync::mpsc;

// Create a channel for command output
let (tx, mut rx) = mpsc::unbounded_channel();

// Execute a command
execute_command("ls -la".to_string(), tx).await;

// Process the output
while let Some(output) = rx.recv().await {
    match output {
        CommandOutput::Started(id, label, cmd) => {
            println!("Started job {} ({}): {}", id, label, cmd);
        }
        CommandOutput::Output(id, text) => {
            println!("Output from job {}: {}", id, text);
        }
        CommandOutput::Completed(id, status) => {
            println!("Job {} completed with status: {}", id, status);
            break;
        }
    }
}
```

## Architecture

This module follows the "Hidden Box/Pin" convention as described in CLAUDE.md:

- ✅ Provides synchronous interfaces with `.await()` called internally
- ✅ Hides async complexity behind channels and task spawning
- ✅ Returns intuitive, domain-specific types (CommandOutput)
- ✅ No Box<dyn Future> or Pin<Box<dyn Future>> in public interfaces

## Error Handling

All errors are properly handled and logged using the tracing crate. No unwrap() calls are used in production code.

## Structure

- **command.rs**: Main interface for executing commands
- **shell.rs**: Platform-specific shell command execution
- **output.rs**: Output handling and processing utilities
- **mod.rs**: Module exports and documentation

Each file is kept under 300 lines as per project conventions.