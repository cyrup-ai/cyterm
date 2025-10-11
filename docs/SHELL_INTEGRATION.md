# Shell Integration

## Overview

The Shell Integration component provides a shell-like command execution environment, handling command parsing, environment variables, and working directory management.

## API Reference

```rust
pub struct Shell {
    // Current environment variables
    env_vars: HashMap<String, String>,
    // Working directory
    current_dir: PathBuf,
    // Process manager
    process_manager: ProcessManager,
}

impl Shell {
    // Create a new shell
    pub fn new() -> Self;
    
    // Execute a shell command
    pub fn execute(&mut self, command: &str) -> Result<ShellOutput>;
    
    // Change working directory
    pub fn cd(&mut self, path: &str) -> Result<()>;
    
    // Set environment variable
    pub fn setenv(&mut self, key: &str, value: &str);
    
    // Get environment variable
    pub fn getenv(&self, key: &str) -> Option<&str>;
    
    // Get current working directory
    pub fn pwd(&self) -> &Path;
    
    // Expand environment variables in a string
    pub fn expand_env_vars(&self, s: &str) -> String;
}

pub struct ShellOutput {
    // Command that was executed
    pub command: String,
    // Exit status
    pub status: ExitStatus,
    // Output lines
    pub output: Vec<String>,
    // Error output
    pub errors: Vec<String>,
}
```

## Implementation Details

The Shell component follows the "Hidden Box/Pin" pattern for asynchronous operations:

```rust
impl Shell {
    pub fn execute(&mut self, command: &str) -> Result<ShellOutput> {
        // Expand environment variables
        let expanded_command = self.expand_env_vars(command);
        
        // Handle built-in commands
        if let Some(output) = self.handle_builtin(&expanded_command)? {
            return Ok(output);
        }
        
        // Spawn process
        let process_id = self.process_manager.spawn(&expanded_command)?;
        
        // Create channels for async completion
        let (tx, rx) = oneshot::channel();
        
        // Store command and channel
        let cmd_string = expanded_command.to_string();
        
        // Spawn task to wait for process completion
        let pm = &self.process_manager;
        let working_dir = self.current_dir.clone();
        
        tokio::spawn(async move {
            // Wait for process to complete
            let status = pm.wait(process_id).await;
            
            // Get output
            let output = pm.get_output(process_id).unwrap_or_default();
            let errors = pm.get_errors(process_id).unwrap_or_default();
            
            // Send result
            let _ = tx.send(ShellOutput {
                command: cmd_string,
                status: status.unwrap_or_else(|_| ExitStatus::from_raw(1)),
                output: output.to_vec(),
                errors: errors.to_vec(),
            });
        });
        
        // Wait for completion or timeout
        match rx.blocking_recv_timeout(Duration::from_secs(30)) {
            Ok(output) => Ok(output),
            Err(_) => {
                // Terminate process on timeout
                self.process_manager.terminate(process_id)?;
                Err(anyhow!("Command timed out: {}", command))
            }
        }
    }
}
```

## Usage Example

```rust
// Create shell
let mut shell = Shell::new();

// Change directory
shell.cd("/tmp")?;

// Set environment variable
shell.setenv("DEBUG", "1");

// Execute command
let output = shell.execute("ls -la")?;

// Check status and output
if output.status.success() {
    for line in output.output {
        println!("{}", line);
    }
} else {
    for line in output.errors {
        eprintln!("{}", line);
    }
}
```

## Integration Points

The Shell Integration component integrates with:

1. **Process Manager**: Executes commands through the process manager
2. **Command History**: Records executed commands
3. **UI Components**: Presents command output and status
4. **Application State**: Maintains environment and directory state

## Built-in Commands

The Shell component implements several built-in commands:

1. **cd**: Change directory
2. **pwd**: Print working directory
3. **echo**: Print text
4. **export**: Set environment variables
5. **env**: List environment variables

Each built-in command is handled directly by the Shell component rather than spawning an external process.
