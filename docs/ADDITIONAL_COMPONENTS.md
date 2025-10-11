# Additional Components Needed for TextareaPrompt Integration

This document outlines the specific additional components needed to fully implement and integrate a TextareaPrompt component with ratatui v0.30.

## Table of Contents

1. [Tab Completion Engine](#tab-completion-engine)
2. [Command Router](#command-router)
3. [Output Buffer](#output-buffer)
4. [Key Binding Manager](#key-binding-manager)
5. [Message Bus](#message-bus)

## Tab Completion Engine

### Purpose

The Tab Completion Engine provides contextual completion suggestions for user input, enhancing the TextareaPrompt's usability.

### API Reference

```rust
pub struct CompletionEngine {
    // Storage for completion providers
    providers: Vec<Box<dyn CompletionProvider>>,
    // Current completion state
    current_completions: Vec<String>,
    // Index of selected completion
    selected_index: Option<usize>,
}

pub trait CompletionProvider {
    /// Generate completions for the given input
    fn provide_completions(&self, input: &str, cursor_position: usize) -> Vec<String>;
    
    /// Check if this provider should be used for the given input
    fn can_provide(&self, input: &str) -> bool;
}

impl CompletionEngine {
    /// Create a new completion engine with default providers
    pub fn new() -> Self;
    
    /// Add a completion provider
    pub fn add_provider<P: CompletionProvider + 'static>(&mut self, provider: P);
    
    /// Get completions for the current input
    pub fn get_completions(&mut self, input: &str, cursor_position: usize) -> &[String];
    
    /// Select the next completion
    pub fn select_next(&mut self) -> Option<&str>;
    
    /// Select the previous completion
    pub fn select_previous(&mut self) -> Option<&str>;
    
    /// Apply the selected completion to the input
    pub fn apply_completion(&self, input: &mut String, cursor_position: &mut usize) -> bool;
}
```

### Implementation Details

1. **Provider Architecture**:
   - File path completion provider
   - Command name completion provider
   - Command argument completion provider
   - Custom completion providers for specific command contexts

2. **Contextual Awareness**:
   - Input parsing to determine completion context
   - Cursor position awareness for partial word completion
   - Support for quoted strings and escaped characters

3. **Integration Points**:
   - Event handling for tab key in TextareaPrompt
   - Rendering completions in a separate UI component
   - Applying selected completions to the input buffer

### Usage Example

```rust
// Create a completion engine with default providers
let mut completion_engine = CompletionEngine::new();

// Add custom completion provider
completion_engine.add_provider(MyCustomCompletionProvider::new());

// In event handling
if event.key_code == KeyCode::Tab {
    let completions = completion_engine.get_completions(&input_text, cursor_position);
    if !completions.is_empty() {
        // Show completions in UI
        show_completions(completions);
        
        // Apply selected completion when user presses enter
        if let Some(selected) = completion_engine.select_next() {
            // Update rendering to indicate selection
        }
    }
}

// When user selects a completion
if completion_engine.apply_completion(&mut input_text, &mut cursor_position) {
    // Input text and cursor position have been updated
    // Update the UI accordingly
}
```

## Command Router

### Purpose

The Command Router handles parsing, validation, and routing of commands entered in the TextareaPrompt to appropriate handlers.

### API Reference

```rust
pub struct CommandRouter {
    // Registry of command handlers
    handlers: HashMap<&'static str, Box<dyn CommandHandler>>,
    // Default handler for unknown commands
    default_handler: Box<dyn CommandHandler>,
}

pub trait CommandHandler {
    /// Handle a command
    fn handle(&self, args: &[&str], context: &mut CommandContext) -> Result<(), CommandError>;
    
    /// Get command description
    fn description(&self) -> &'static str;
    
    /// Get command usage examples
    fn usage(&self) -> &'static str;
}

pub struct CommandContext {
    // Command execution environment
    pub working_directory: PathBuf,
    pub environment: HashMap<String, String>,
    pub output: OutputBuffer,
    pub history: CommandHistory,
    // Additional context needed by commands
}

impl CommandRouter {
    /// Create a new command router
    pub fn new() -> Self;
    
    /// Register a command handler
    pub fn register<H: CommandHandler + 'static>(&mut self, command: &'static str, handler: H);
    
    /// Set the default handler for unknown commands
    pub fn set_default_handler<H: CommandHandler + 'static>(&mut self, handler: H);
    
    /// Route a command to the appropriate handler
    pub fn route(&self, command_line: &str, context: &mut CommandContext) -> Result<(), CommandError>;
    
    /// Get a list of all registered commands
    pub fn list_commands(&self) -> Vec<(&'static str, &'static str)>;
}
```

### Implementation Details

1. **Command Parsing**:
   - Shell-like argument parsing (respect quotes, escapes)
   - Environment variable expansion
   - Command aliasing support

2. **Handler Registration**:
   - Built-in command handlers
   - Plugin system for external handlers
   - Default handler for system commands

3. **Integration Points**:
   - TextareaPrompt submits commands to router on Enter key
   - Router executes command and sends output to buffer
   - Status updates reflect in UI components

### Usage Example

```rust
// Create router with standard handlers
let mut router = CommandRouter::new();

// Register built-in commands
router.register("cd", ChangeDirectoryHandler::new());
router.register("help", HelpCommandHandler::new(&router));

// Set default handler for system commands
router.set_default_handler(SystemCommandHandler::new());

// Create command context
let mut context = CommandContext {
    working_directory: std::env::current_dir().unwrap(),
    environment: std::env::vars().collect(),
    output: output_buffer.clone(),
    history: command_history.clone(),
};

// Handle command from TextareaPrompt
let command_line = textarea_prompt.get_content();
if let Err(e) = router.route(&command_line, &mut context) {
    // Show error in output buffer
    context.output.append_line(&format!("Error: {}", e));
}
```

## Output Buffer

### Purpose

The Output Buffer stores and manages command execution output, providing a scrollable view that can be rendered to the UI.

### API Reference

```rust
pub struct OutputBuffer {
    // Lines of output
    lines: Vec<OutputLine>,
    // Maximum number of lines to store
    max_lines: usize,
    // Current scroll position
    scroll_offset: usize,
    // Internal mutex for thread safety
    inner: Arc<Mutex<OutputBufferInner>>,
}

pub struct OutputLine {
    // Content of the line
    pub content: String,
    // Style of the line
    pub style: Style,
    // Timestamp of when the line was added
    pub timestamp: DateTime<Utc>,
}

impl OutputBuffer {
    /// Create a new output buffer
    pub fn new(max_lines: usize) -> Self;
    
    /// Append a line to the buffer
    pub fn append_line(&self, line: &str);
    
    /// Append a styled line to the buffer
    pub fn append_styled_line(&self, line: &str, style: Style);
    
    /// Clear the buffer
    pub fn clear(&self);
    
    /// Get a writer interface for the buffer
    pub fn writer(&self) -> OutputWriter;
    
    /// Set scroll offset
    pub fn set_scroll_offset(&mut self, offset: usize);
    
    /// Scroll up by n lines
    pub fn scroll_up(&mut self, lines: usize);
    
    /// Scroll down by n lines
    pub fn scroll_down(&mut self, lines: usize);
    
    /// Get visible lines based on current scroll offset
    pub fn visible_lines(&self, max_lines: usize) -> Vec<&OutputLine>;
}

/// Writer implementation for output buffer to use with std::io::Write
pub struct OutputWriter {
    buffer: Arc<Mutex<OutputBufferInner>>,
    line_buffer: String,
}

impl Write for OutputWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize>;
    fn flush(&mut self) -> std::io::Result<()>;
}
```

### Implementation Details

1. **Line Management**:
   - Efficient circular buffer implementation
   - ANSI escape sequence parsing for terminal output
   - Line wrapping options

2. **Styling Support**:
   - Style inheritance and composition
   - Support for ANSI color codes in output
   - Theme-aware styling

3. **Integration Points**:
   - Command handlers write to output buffer
   - UI components render visible portion of buffer
   - Scrolling triggered by UI navigation events

### Usage Example

```rust
// Create output buffer
let output_buffer = OutputBuffer::new(1000);

// Write output from command execution
output_buffer.append_line("Command started");

// Get writer for command output
let mut writer = output_buffer.writer();
let process = Command::new("ls")
    .stdout(Stdio::piped())
    .spawn()?;

// Stream command output to buffer
std::io::copy(&mut process.stdout.unwrap(), &mut writer)?;

// Render buffer in UI
let visible_lines = output_buffer.visible_lines(term_height);
frame.render_widget(
    Paragraph::new(visible_lines.iter().map(|l| l.content.clone()).collect::<Vec<_>>().join("\n"))
        .style(style)
        .block(Block::default().borders(Borders::ALL).title("Output")),
    output_area,
);
```

## Key Binding Manager

### Purpose

The Key Binding Manager maps keyboard inputs to actions, allowing for customizable keybindings throughout the application, including for the TextareaPrompt.

### API Reference

```rust
pub struct KeyBindingManager {
    // Mapping of key combinations to actions
    bindings: HashMap<KeyCombo, Action>,
    // Mode-specific bindings
    mode_bindings: HashMap<InputMode, HashMap<KeyCombo, Action>>,
    // Current input mode
    current_mode: InputMode,
}

pub struct KeyCombo {
    // Key code
    pub code: KeyCode,
    // Modifier keys
    pub modifiers: KeyModifiers,
}

pub enum Action {
    // Editor actions
    MoveCursorLeft,
    MoveCursorRight,
    MoveCursorUp,
    MoveCursorDown,
    DeleteChar,
    Backspace,
    HistoryPrevious,
    HistoryNext,
    AcceptCompletion,
    CancelCompletion,
    ExecuteCommand,
    // Application actions
    Quit,
    Help,
    TogglePane,
    ScrollUp,
    ScrollDown,
    // Custom actions
    Custom(String),
}

pub enum InputMode {
    Normal,
    Insert,
    Command,
    Visual,
    // Additional modes
}

impl KeyBindingManager {
    /// Create a new key binding manager with default bindings
    pub fn new() -> Self;
    
    /// Add a key binding
    pub fn add_binding(&mut self, key: KeyCombo, action: Action);
    
    /// Add a mode-specific key binding
    pub fn add_mode_binding(&mut self, mode: InputMode, key: KeyCombo, action: Action);
    
    /// Set the current input mode
    pub fn set_mode(&mut self, mode: InputMode);
    
    /// Get the action for a key event
    pub fn get_action(&self, key: &KeyEvent) -> Option<Action>;
    
    /// Load key bindings from configuration
    pub fn load_from_config(&mut self, config: &Config);
    
    /// Save current key bindings to configuration
    pub fn save_to_config(&self, config: &mut Config);
}
```

### Implementation Details

1. **Key Combination Support**:
   - Multiple modifier keys (Ctrl, Alt, Shift)
   - Special key handling (F-keys, arrows)
   - Timeout for multi-key combinations

2. **Mode-Specific Bindings**:
   - Different key behaviors based on current mode
   - Mode switching commands
   - Default keybindings per mode

3. **Integration Points**:
   - TextareaPrompt uses bindings for navigation
   - Application passes events to binding manager
   - Actions trigger component behaviors

### Usage Example

```rust
// Create key binding manager
let mut key_manager = KeyBindingManager::new();

// Add custom bindings
key_manager.add_binding(
    KeyCombo { code: KeyCode::Char('s'), modifiers: KeyModifiers::CONTROL },
    Action::Custom("save".to_string()),
);

// Set input mode
key_manager.set_mode(InputMode::Insert);

// In event handling
if let Event::Key(key) = event {
    if let Some(action) = key_manager.get_action(&key) {
        match action {
            Action::MoveCursorLeft => textarea_prompt.move_cursor_left(),
            Action::MoveCursorRight => textarea_prompt.move_cursor_right(),
            Action::ExecuteCommand => {
                let command = textarea_prompt.get_content();
                command_router.route(&command, &mut context)?;
            },
            Action::Custom(name) if name == "save" => {
                // Handle custom action
            },
            _ => { /* Other actions */ }
        }
    }
}
```

## Message Bus

### Purpose

The Message Bus enables loose coupling between components by providing a publish-subscribe communication system, allowing TextareaPrompt to communicate with other components.

### API Reference

```rust
pub struct MessageBus {
    // Subscribers
    subscribers: Arc<Mutex<HashMap<MessageType, Vec<Weak<dyn MessageHandler>>>>>,
    // Internal sender/receiver
    tx: UnboundedSender<Message>,
    rx: UnboundedReceiver<Message>,
}

pub trait MessageHandler: Send + Sync {
    /// Handle a message
    fn handle_message(&self, message: &Message);
    
    /// Get the types of messages this handler is interested in
    fn message_types(&self) -> Vec<MessageType>;
}

pub struct Message {
    // Type of message
    pub msg_type: MessageType,
    // Message payload
    pub payload: Box<dyn Any + Send + Sync>,
    // Source component ID
    pub source: String,
    // Timestamp
    pub timestamp: DateTime<Utc>,
}

pub enum MessageType {
    CommandExecuted,
    CommandFailed,
    InputChanged,
    ModeChanged,
    StatusUpdated,
    // Additional message types
}

impl MessageBus {
    /// Create a new message bus
    pub fn new() -> Self;
    
    /// Subscribe to messages
    pub fn subscribe<H: MessageHandler + 'static>(&self, handler: Arc<H>) -> SubscriptionToken;
    
    /// Publish a message
    pub fn publish(&self, message: Message);
    
    /// Process all pending messages
    pub fn process_messages(&mut self);
    
    /// Create a sender that can publish messages to this bus
    pub fn create_sender(&self) -> MessageSender;
}

/// Token for managing subscriptions
pub struct SubscriptionToken {
    token_id: Uuid,
    bus: Weak<Mutex<HashMap<MessageType, Vec<Weak<dyn MessageHandler>>>>>,
}

impl Drop for SubscriptionToken {
    fn drop(&mut self) {
        // Unsubscribe when token is dropped
    }
}

/// Sender for publishing messages to the bus
pub struct MessageSender {
    tx: UnboundedSender<Message>,
    source: String,
}

impl MessageSender {
    /// Send a message with the given type and payload
    pub fn send<T: Send + Sync + 'static>(&self, msg_type: MessageType, payload: T);
}
```

### Implementation Details

1. **Message Routing**:
   - Type-based message filtering
   - Weak references to prevent memory leaks
   - Automatic subscription cleanup

2. **Async Support**:
   - Non-blocking message publishing
   - Batch message processing
   - Priority message queues

3. **Integration Points**:
   - TextareaPrompt publishes input and command events
   - Command handlers send execution status
   - UI components react to state changes

### Usage Example

```rust
// Create message bus
let message_bus = MessageBus::new();

// Create component with message handler
struct MyComponent {
    name: String,
    message_sender: MessageSender,
}

impl MessageHandler for MyComponent {
    fn handle_message(&self, message: &Message) {
        match message.msg_type {
            MessageType::CommandExecuted => {
                if let Some(cmd) = message.payload.downcast_ref::<String>() {
                    println!("Command executed: {}", cmd);
                }
            },
            _ => {}
        }
    }
    
    fn message_types(&self) -> Vec<MessageType> {
        vec![MessageType::CommandExecuted, MessageType::CommandFailed]
    }
}

// Subscribe component to message bus
let component = Arc::new(MyComponent {
    name: "MyComponent".to_string(),
    message_sender: message_bus.create_sender(),
});
let _token = message_bus.subscribe(component.clone());

// Textarea prompt publishes message when command is executed
let message_sender = message_bus.create_sender();
message_sender.send(
    MessageType::CommandExecuted,
    textarea_prompt.get_content()
);

// Process messages in main loop
message_bus.process_messages();
```

These additional components provide a complete ecosystem for the TextareaPrompt, enabling rich functionality through clean, modular design.
