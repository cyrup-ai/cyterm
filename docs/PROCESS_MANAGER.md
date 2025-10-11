# Process Manager

## Overview

The Process Manager component handles the creation, monitoring, and termination of external processes in the application. It provides a clean interface for executing commands and managing their lifecycle.

## API Reference

```rust
pub struct ProcessManager {
    // Active processes
    processes: HashMap<ProcessId, Process>,
    // Configuration
    config: ProcessConfig,
}

impl ProcessManager {
    // Create a new process manager
    pub fn new(config: ProcessConfig) -> Self;
    
    // Create a new process with specified command
    pub fn spawn(&mut self, command: &str) -> Result<ProcessId>;
    
    // Terminate a running process
    pub fn terminate(&mut self, id: ProcessId) -> Result<()>;
    
    // Check if a process is running
    pub fn is_running(&self, id: ProcessId) -> bool;
    
    // Get output from a process
    pub fn get_output(&self, id: ProcessId) -> Option<&[String]>;
    
    // Wait for a process to complete
    pub fn wait(&mut self, id: ProcessId) -> Result<ExitStatus>;
    
    // Send input to a process
    pub fn send_input(&mut self, id: ProcessId, input: &str) -> Result<()>;
}
```

## Implementation Details

The Process Manager uses tokio for asynchronous process handling while providing a synchronous interface to the rest of the application, following the "Hidden Box/Pin" pattern:

```rust
impl ProcessManager {
    pub fn spawn(&mut self, command: &str) -> Result<ProcessId> {
        // Parse command
        let (program, args) = parse_command(command)?;
        
        // Create process ID
        let id = generate_process_id();
        
        // Create channels for communication
        let (stdout_tx, stdout_rx) = mpsc::unbounded_channel();
        let (stderr_tx, stderr_rx) = mpsc::unbounded_channel();
        
        // Spawn process
        let child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        
        // Spawn async tasks to handle output streams
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        
        // Handle stdout
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let _ = stdout_tx.send(line);
            }
        });
        
        // Handle stderr
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let _ = stderr_tx.send(line);
            }
        });
        
        // Store process
        self.processes.insert(id, Process {
            child,
            stdout_rx,
            stderr_rx,
            // Other fields
        });
        
        Ok(id)
    }
}
```

## Usage Example

```rust
// Create process manager
let mut process_manager = ProcessManager::new(ProcessConfig::default());

// Spawn a process
let process_id = process_manager.spawn("ls -la")?;

// Check if process is running
if process_manager.is_running(process_id) {
    println!("Process is running");
}

// Get output from process
if let Some(output) = process_manager.get_output(process_id) {
    for line in output {
        println!("{}", line);
    }
}

// Terminate process
process_manager.terminate(process_id)?;
```

## Integration Points

The Process Manager integrates with:

1. **Shell Integration**: Executes commands through the Process Manager
2. **UI Components**: Displays process output and status
3. **Application State**: Tracks running processes
4. **Event Loop**: Updates process status and handles output

## Performance Considerations

1. **Output Buffering**: Process output is buffered to prevent memory issues with large outputs
2. **Async I/O**: All I/O operations are handled asynchronously for better performance
3. **Resource Cleanup**: Terminated processes are properly cleaned up to avoid resource leaks
