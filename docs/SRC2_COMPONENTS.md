# src2 Component Documentation

This document provides an overview of the existing components in the src2 directory, with focus on how they interact and function together.

## Executor Components

### Process Manager

The process manager handles the creation, monitoring, and termination of external processes:

```rust
pub struct ProcessManager {
    // Active processes
    processes: HashMap<ProcessId, Process>,
    // Configuration
    config: ProcessConfig,
}

impl ProcessManager {
    // Create a new process with specified command
    pub fn spawn(&mut self, command: &str) -> Result<ProcessId>;
    
    // Terminate a running process
    pub fn terminate(&mut self, id: ProcessId) -> Result<()>;
    
    // Check if a process is running
    pub fn is_running(&self, id: ProcessId) -> bool;
    
    // Get output from a process
    pub fn get_output(&self, id: ProcessId) -> Option<&[String]>;
}
```

### Shell Integration

Provides shell-like command execution and environment handling:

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
    // Execute a shell command
    pub fn execute(&mut self, command: &str) -> Result<ShellOutput>;
    
    // Change working directory
    pub fn cd(&mut self, path: &str) -> Result<()>;
    
    // Set environment variable
    pub fn setenv(&mut self, key: &str, value: &str);
    
    // Get environment variable
    pub fn getenv(&self, key: &str) -> Option<&str>;
}
```

## History Components

### Command History

Stores and manages command history with persistence:

```rust
pub struct CommandHistory {
    // Command history items
    items: Vec<String>,
    // Maximum size
    max_size: usize,
    // Current position when navigating
    position: Option<usize>,
    // File path for persistence
    file_path: PathBuf,
}

impl CommandHistory {
    // Add a command to history
    pub fn add(&mut self, command: String);
    
    // Navigate to previous command
    pub fn previous(&mut self) -> Option<&str>;
    
    // Navigate to next command
    pub fn next(&mut self) -> Option<&str>;
    
    // Load history from disk
    pub fn load(&mut self) -> Result<()>;
    
    // Save history to disk
    pub fn save(&self) -> Result<()>;
}
```

## UI Components

### Tab View

Manages multiple tabs in the UI:

```rust
pub struct TabView<T> {
    // Tabs with their content
    tabs: Vec<(String, T)>,
    // Currently selected tab
    selected: usize,
    // Tab style
    style: TabStyle,
}

impl<T> TabView<T> {
    // Add a new tab
    pub fn add_tab(&mut self, title: String, content: T);
    
    // Remove a tab
    pub fn remove_tab(&mut self, index: usize) -> Option<T>;
    
    // Select a tab
    pub fn select(&mut self, index: usize);
    
    // Get currently selected tab content
    pub fn current(&self) -> Option<&T>;
    
    // Get mutable reference to current tab content
    pub fn current_mut(&mut self) -> Option<&mut T>;
}
```

### Throbber

Animated loading indicator:

```rust
pub struct Throbber {
    // Animation frames
    frames: Vec<String>,
    // Current frame index
    current_frame: usize,
    // Animation speed
    speed: Duration,
    // Last update time
    last_update: Instant,
    // Whether the throbber is active
    active: bool,
}

impl Throbber {
    // Update animation state
    pub fn update(&mut self);
    
    // Start animation
    pub fn start(&mut self);
    
    // Stop animation
    pub fn stop(&mut self);
    
    // Get current frame
    pub fn current_frame(&self) -> &str;
}
```

### Command Input

Handles command input and styling:

```rust
pub fn create_styled_input_lines<'a>(input_str: &'a str, prompt: &'a str) -> Vec<Line<'a>> {
    // Create styled input lines with prompt and syntax highlighting
}

pub fn create_command_block(completions: &[String]) -> Block<'static> {
    // Create a command input block with styling
}
```

## Highlighting Components

### Syntax Highlighter

Provides syntax highlighting for shell commands and other code:

```rust
pub fn highlight_shell_command(cmd: &str) -> Vec<(Style, String)> {
    // Highlight shell command with syntax highlighting
}

pub fn highlight_text(
    text: &str,
    syntax: Option<&SyntaxReference>,
) -> Option<Vec<Vec<(Style, String)>>> {
    // Apply syntax highlighting to text using syntect
}

pub fn convert_style(style: &SyntectStyle) -> Style {
    // Convert syntect style to ratatui style
}
```

## App Components

### Application State

Central state management for the application:

```rust
pub struct AppState {
    // Current command
    command: String,
    // Command history
    history: CommandHistory,
    // Output buffer
    output: Vec<String>,
    // Active processes
    processes: HashMap<ProcessId, ProcessInfo>,
    // UI state
    ui_state: UiState,
    // Configuration
    config: AppConfig,
}

impl AppState {
    // Handle user input
    pub fn handle_input(&mut self, input: &str) -> Result<Action>;
    
    // Execute command
    pub fn execute_command(&mut self, command: &str) -> Result<()>;
    
    // Update state
    pub fn update(&mut self) -> Result<()>;
}
```

### Error Handling

Consistent error handling throughout the application:

```rust
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Command error: {0}")]
    CommandError(#[from] CommandError),
    
    #[error("I/O error: {0}")]
    IoError(#[from] std::io::Error),
    
    #[error("Configuration error: {0}")]
    ConfigError(String),
    
    #[error("Process error: {0}")]
    ProcessError(#[from] ProcessError),
}

pub type Result<T> = std::result::Result<T, AppError>;
```

## Component Integration

These components work together to create a cohesive application:

1. **User Input Flow**:
   - User types in Command Input
   - Input is styled with Syntax Highlighter
   - Command History provides navigation
   - Tab completion suggests completions

2. **Command Execution Flow**:
   - Command Input submits command to Shell
   - Shell uses Process Manager to execute command
   - Command is added to Command History
   - Output is displayed in UI
   
3. **UI Rendering Flow**:
   - Tab View organizes multiple sessions
   - Throbber indicates running processes
   - Command Input provides interactive prompt
   - UI components update based on Application State

This document covers the main components in src2 that work together to create the terminal application. Each component has a specific role and integrates with others to provide a complete user experience.
