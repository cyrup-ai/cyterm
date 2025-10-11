# Command Executor

## Overview

The Command Executor component provides a thread-safe mechanism for executing shell commands with proper environment configuration and output capturing. It implements the "Hidden Box/Pin" pattern for managing asynchronous operations without exposing complex async machinery, and integrates seamlessly with ratatui's Widget and StatefulWidget components.

### Component Architecture

```ascii
┌───────────────────┐     ┌────────────────────┐
│  CommandExecutor  │────▶│    OutputBuffer    │
└───────────────────┘     └────────────────────┘
         │                          ▲
         ▼                          │
┌───────────────────┐     ┌────────────────────┐
│    tokio::task    │────▶│   Command Output   │
└───────────────────┘     └────────────────────┘
```

The architecture follows ratatui's separation of state and rendering using both the Widget and StatefulWidget patterns. Commands are executed asynchronously with tokio tasks while providing a synchronous interface to the rest of the application.

## API Reference

```rust
/// CommandExecutor widget that renders command execution state
pub struct CommandExecutor;

/// CommandExecutorState that manages command execution
pub struct CommandExecutorState {
    command_tx: mpsc::Sender<CommandRequest>,
    result_rx: mpsc::Receiver<CommandResult>,
    history: Vec<CommandExecution>,
    layout_state: DynamicLayoutState,
}

impl CommandExecutor {
    /// Create a new CommandExecutor widget
    pub fn new() -> Self;
}

impl StatefulWidget for CommandExecutor {
    type State = CommandExecutorState;
    
    /// Render the command execution state
    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State);
}

impl CommandExecutorState {
    /// Create a new CommandExecutorState
    pub fn new() -> Self;
    
    /// Execute a command and update state
    pub fn execute(&mut self, command: &str);
    
    /// Get styled command output using Line/Span system
    pub fn styled_output(&self) -> Text<'static>;
    
    /// Update dynamic layout based on content
    pub fn update_layout(&mut self, area: Rect);
}

/// Dynamic layout state for responsive UI
pub struct DynamicLayoutState {
    output_percentage: u16,
    prompt_percentage: u16,
}

impl DynamicLayoutState {
    /// Create layout areas based on content and window size
    pub fn create_layout(&self, area: Rect) -> Rc<[Rect]>;
    
    /// Adjust layout based on content amount
    pub fn adjust_for_content(&mut self, line_count: usize);
}
```

## Implementation Details

The Command Executor implements shell command execution with robust output handling and integration with ratatui's Line/Span system. It uses dynamic layouts to adjust the display based on content:

```rust
pub fn execute_command(args: &[&str], tx: mpsc::Sender<Message>) {
    if args.is_empty() {
        return;
    }

    // Use the command as the label
    let label = args[0];
    let command = args.join(" ");

    // Generate a simple job ID (timestamp-based)
    let job_id = format!(
        "{}",
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    );

    // Notify that job started
    let _ = tx.send(Message::JobStarted(
        job_id.clone(),
        label.to_string(),
        command.clone(),
    ));

    // Create unified view command sender
    let (entry_tx, entry_rx) = mpsc::channel::<CommandMessage>();

    // Set up entry receiver thread
    let tx_clone = tx.clone();
    thread::spawn(move || loop {
        match entry_rx.recv() {
            Ok(CommandMessage::EntryOutput(id, output)) => {
                let _ = tx_clone.send(Message::JobOutput(id, output));
            }
            Ok(CommandMessage::EntryCompleted(id, status)) => {
                let _ = tx_clone.send(Message::JobCompleted(id, status));
                break;
            }
            Err(_) => break,
        }
    });

    // Always run the command through shell for better compatibility
    let child = if !args.is_empty() {
        let full_command = args.join(" ");

        // Run through appropriate shell based on OS
        #[cfg(target_family = "unix")]
        {
            // Detect shell from environment
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());

            // Create enhanced command that loads shell config and preserves aliases
            let enhanced_command = format!(
                r#"
                shell_function() {{
                    # Source appropriate config files based on current shell
                    if [[ "$SHELL" == *"zsh"* ]]; then
                        # For ZSH - ensure we load all configs including aliases
                        source ~/.zshrc 2>/dev/null
                        source ~/.zsh_aliases 2>/dev/null
                        setopt aliases
                    elif [[ "$SHELL" == *"bash"* ]]; then
                        # For Bash - ensure aliases are loaded
                        source ~/.bashrc 2>/dev/null
                        source ~/.bash_aliases 2>/dev/null
                        shopt -s expand_aliases
                    fi
                    
                    # Execute the original command with alias expansion enabled
                    eval "{}"
                }}
                shell_function
                "#,
                full_command
            );

            // Create shell command with enhanced color support
            let mut command = Command::new(&shell);
            command
                .arg("-c")
                .arg(enhanced_command)
                .env("CLICOLOR_FORCE", "1")
                .env("COLORTERM", "truecolor")
                .env("TERM", "xterm-256color")
                .env("FORCE_COLOR", "true")
                .env("LS_COLORS", std::env::var("LS_COLORS").unwrap_or_default())
                .env("ZLS_COLORS", std::env::var("ZLS_COLORS").unwrap_or_default())
                .env("NO_COLOR", "")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            // Preserve any existing color-related environment variables
            for (key, value) in std::env::vars() {
                if key.contains("COLOR") || key.contains("color") || key.ends_with("_COLORS") {
                    command.env(key, value);
                }
            }

            command.spawn()
        }
        #[cfg(target_family = "windows")]
        {
            Command::new("cmd")
                .arg("/C")
                .arg(full_command)
                .env("ANSICON", "1")
                .env("TERM", "xterm-256color")
                .env("COLORTERM", "truecolor")
                .env("FORCE_COLOR", "true")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
        }
    } else {
        // Handle case where no command is provided
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "No command specified",
        ))
    };

    // Handle process output
    match child {
        Ok(mut child) => {
            // Process stdout in a separate thread
            if let Some(stdout) = child.stdout.take() {
                let entry_tx_clone = entry_tx.clone();
                let job_id_clone = job_id.clone();

                thread::spawn(move || {
                    let mut reader = BufReader::new(stdout);
                    let mut buffer = Vec::new();
                    let mut chunk = [0; 1024];
                    
                    loop {
                        match reader.read(&mut chunk) {
                            Ok(0) => break, // End of stream
                            Ok(n) => {
                                // Process output chunk
                                buffer.extend_from_slice(&chunk[..n]);
                                
                                if let Ok(chunk_str) = String::from_utf8(buffer.clone()) {
                                    let _ = entry_tx_clone.send(CommandMessage::EntryOutput(
                                        job_id_clone.clone(),
                                        chunk_str,
                                    ));
                                    
                                    // Clear buffer after sending
                                    buffer.clear();
                                }
                            }
                            Err(_) => break,
                        }
                    }
                });
            }

            // Process stderr in a separate thread
            if let Some(stderr) = child.stderr.take() {
                // Similar stderr handling with error formatting
                // ...
            }

            // Wait for process completion in a separate thread
            let entry_tx_clone = entry_tx.clone();
            let job_id_clone = job_id.clone();
            
            thread::spawn(move || {
                // Wait for process to complete
                let status = match child.wait() {
                    Ok(status) => {
                        if status.success() {
                            "Completed successfully".to_string()
                        } else {
                            format!("Failed with exit code: {}", status.code().unwrap_or(-1))
                        }
                    }
                    Err(e) => format!("Error waiting for command: {}", e),
                };

                // Send completion message
                let _ = entry_tx_clone.send(CommandMessage::EntryCompleted(
                    job_id_clone,
                    status,
                ));
            });
        }
        Err(e) => {
            // Handle command spawn failure
            let _ = entry_tx.send(CommandMessage::EntryOutput(
                job_id.clone(),
                format!("Error: Failed to start command: {}", e),
            ));
            
            let _ = entry_tx.send(CommandMessage::EntryCompleted(
                job_id.clone(),
                "Failed to start".to_string(),
            ));
        }
    }
}
```

## "Hidden Box/Pin" Pattern and Dynamic Layouts

### Asynchronous Command Execution

The CommandExecutor follows the "Hidden Box/Pin" pattern to provide a clean synchronous API while handling asynchronous operations internally:

1. No exposed futures or `async` trait methods
2. All async machinery hidden behind channels and spawned tasks
3. Synchronous methods that internally use `.await`
4. Thread-safe communication via mpsc channels

### Dynamic Layout Implementation

The CommandExecutor uses dynamic layouts to adjust the UI based on output volume:

```rust
impl DynamicLayoutState {
    pub fn create_layout(&self, area: Rect) -> Rc<[Rect]> {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(self.output_percentage),
                Constraint::Percentage(self.prompt_percentage),
            ])
            .split(area)
    }
    
    pub fn adjust_for_content(&mut self, line_count: usize) {
        // Dynamically adjust layout based on content
        self.output_percentage = if line_count > 50 {
            80
        } else if line_count > 20 {
            70
        } else {
            60
        };
        
        self.prompt_percentage = 100 - self.output_percentage;
    }
}
```

This allows the UI to be responsive to the current command output, giving more space to the output area when there are many lines to display.

The Command Executor implements the "Hidden Box/Pin" pattern through:

1. **Synchronous API**: The `execute_command` function has a synchronous signature
2. **Channel-Based Communication**: Uses `mpsc::channel` for asynchronous notification
3. **Thread Spawning**: Offloads execution to background threads
4. **No Exposed Futures**: No `async/await` or Future types in the public API
5. **Clear Domain Types**: Uses domain-specific message types (`Message`, `CommandMessage`)

## Usage Example

```rust
// Create a channel for command results
let (tx, rx) = mpsc::channel::<Message>();

// Execute a command
let args = vec!["ls", "-la"];
execute_command(&args, tx.clone());

// Process messages in the application event loop
loop {
    match rx.try_recv() {
        Ok(Message::JobStarted(id, label, command)) => {
            // Handle job started
            app.add_job(id.clone(), label, command);
        }
        Ok(Message::JobOutput(id, output)) => {
            // Handle job output
            app.add_job_output(&id, output);
        }
        Ok(Message::JobCompleted(id, status)) => {
            // Handle job completion
            app.complete_job(&id, status);
        }
        Err(mpsc::TryRecvError::Empty) => {
            // No messages, continue with other app logic
        }
        Err(mpsc::TryRecvError::Disconnected) => {
            // Channel disconnected, handle error
            break;
        }
    }
    
    // Update UI
    terminal.draw(|f| {
        draw_ui(f, &app);
    })?;
}
```

## Shell Compatibility

The Command Executor ensures compatibility with different shells:

1. **Unix Systems**:
   - Automatically detects the current shell (bash/zsh)
   - Sources appropriate shell configuration files
   - Enables alias expansion for both bash and zsh
   - Preserves environment variables and shell features

2. **Windows Systems**:
   - Uses CMD for command execution
   - Configures terminal environment for color support

## Color Support

The executor ensures proper color output across different terminals:

```rust
// Create shell command with enhanced color support
let mut command = Command::new(&shell);
command
    .env("CLICOLOR_FORCE", "1")     // Force color output even when piped
    .env("COLORTERM", "truecolor")  // Enable true color support
    .env("TERM", "xterm-256color")  // Suggest 256 color terminal
    .env("FORCE_COLOR", "true")     // Many tools check this
    .env("LS_COLORS", std::env::var("LS_COLORS").unwrap_or_default())
    .env("ZLS_COLORS", std::env::var("ZLS_COLORS").unwrap_or_default())
    .env("NO_COLOR", "");           // Ensure NO_COLOR is not set

// Preserve any existing color-related environment variables
for (key, value) in std::env::vars() {
    if key.contains("COLOR") || key.contains("color") || key.ends_with("_COLORS") {
        command.env(key, value);
    }
}
```

## Integration Points

The Command Executor component integrates with:

1. **Message System**: Sends command events through channels
2. **Process Manager**: Creates and monitors child processes
3. **Output Buffer**: Streams output to the application UI
4. **Shell Integration**: Provides shell-like execution environment
5. **Unified View**: Updates UI with command results
