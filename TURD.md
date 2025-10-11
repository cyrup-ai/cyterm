# Technical Debt and Remediation Document (TURD)

## Overview
This document catalogs all non-production code patterns, oversized files requiring decomposition, and their comprehensive remediation plans.

---

## 1. NON-PRODUCTION CODE VIOLATIONS

### 1.1 Command Prompt: Incomplete Implementation Comment
**File:** `src/components/command_prompt.rs:214`  
**Violation:** "for now" language suggesting temporary implementation  
**Code Context:**
```rust
// Use empty completions for now (will be populated by App later if needed)
let block = self.create_command_block(&[]);
```

**Analysis:** This is actually legitimate architecture where App manages completions and provides them to the component. The comment incorrectly suggests temporariness.

**Resolution:**
- Replace comment with: `// Completions managed by App; passed via update methods`
- Verify Component trait properly exposes completion update methods
- Add documentation explaining the separation of concerns
- Ensure no actual incomplete implementation exists

**Technical Notes:**
The CommandPrompt component should remain stateless regarding completions. The App owns completion state and passes it during rendering. This is proper separation of concerns, not a temporary workaround.

---

### 1.2 App Module: Mouse Event Handling Incomplete
**File:** `src/app/mod.rs:775`  
**Violation:** "for now" with future feature placeholder  
**Code Context:**
```rust
_ => {
    // Ignore other mouse events for now
    // Future: MouseEventKind::Down(MouseButton::Left) for click-to-select
}
```

**Analysis:** This is a planned feature that violates "REAL WORLD" rules - no "for now", "in production we'll...", etc.

**Resolution - Full Implementation Required:**

1. **Implement Click-to-Select Functionality**
   - Add state tracking for mouse selection: `mouse_selection: Option<SelectionRange>`
   - Implement `MouseEventKind::Down(MouseButton::Left)` handling
   - Calculate clicked position relative to rendered content
   - Update selection state on click
   - Implement click-and-drag selection if needed

2. **Handle All Mouse Events Properly**
   ```rust
   MouseEventKind::Down(MouseButton::Left) => {
       self.handle_mouse_click(column, row)?;
   }
   MouseEventKind::Up(MouseButton::Left) => {
       self.handle_mouse_release(column, row)?;
   }
   MouseEventKind::Drag(MouseButton::Left) => {
       self.handle_mouse_drag(column, row)?;
   }
   MouseEventKind::Down(MouseButton::Right) => {
       self.handle_context_menu(column, row)?;
   }
   _ => {} // Only ignore truly irrelevant events
   ```

3. **Add Selection State Management**
   - Create `src/app/selection.rs` module
   - Implement `SelectionRange` struct with start/end positions
   - Add methods: `start_selection()`, `update_selection()`, `clear_selection()`, `get_selected_text()`

4. **Update UI Rendering**
   - Modify components to highlight selected regions
   - Add selection styles to config
   - Implement copy-to-clipboard on selection

**Technical Notes:**
Full mouse interaction is essential for modern terminal UIs. This cannot be deferred. Implementation should support:
- Single click to position cursor
- Click-and-drag to select text
- Double-click to select word
- Triple-click to select line
- Right-click for context menu

---

### 1.3 App Module: Hardcoded Keybinding Fallback
**File:** `src/app/mod.rs:802`  
**Violation:** "backward compatibility" hardcoded keybindings instead of full config-driven approach  
**Code Context:**
```rust
} else {
    // Fallback to hardcoded keybindings for backward compatibility
    match key.code {
        // Quit actions
        KeyCode::Char('q') if key.modifiers.contains(KeyModifiers::CONTROL) => {
```

**Analysis:** The system has config-driven keybindings but falls back to hardcoded values "for backward compatibility". This violates production standards - all keybindings should be config-driven with no fallback.

**Resolution - Eliminate Hardcoded Fallback:**

1. **Ensure Complete Default Config**
   - Verify `.config/config.json5` contains ALL keybindings
   - Map every hardcoded keybinding currently in the fallback to config
   - No gaps should exist in default configuration

2. **Remove Fallback Logic Entirely**
   ```rust
   let action = self
       .config
       .keybindings
       .get(&current_mode)
       .and_then(|mode_bindings| mode_bindings.get(&vec![key]))
       .cloned();
   
   if let Some(action) = action {
       self.handle_action(action)?;
   }
   // No fallback - if not in config, key is unbound
   ```

3. **Add Config Validation**
   - Create `src/config/validation.rs`
   - Implement `validate_required_keybindings()` function
   - Check that critical actions (Quit, Help, etc.) are bound
   - Return clear error if essential keybindings missing
   - Add validation call during Config::new()

4. **Update Documentation**
   - Document all available actions in config
   - Provide migration guide if users have custom configs
   - Add examples for common keybinding customizations

**Technical Notes:**
The "backward compatibility" excuse is invalid for a production system. If config format changed, provide migration tools. The application should either:
- Load complete config with all bindings, OR
- Fail fast with clear error message about missing config

Never silently fall back to hardcoded values - this creates hidden behavior and makes the config system unreliable.

---

### 1.4 Terminal Module: Exposed spawn_blocking Violates Async Conventions
**File:** `src/executor/terminal.rs:77,106`  
**Violation:** Uses `tokio::task::spawn_blocking` which violates CLAUDE.md async conventions  
**Code Context:**
```rust
// Line 77
task::spawn_blocking(move || {
    let mut child = match pair.slave.spawn_command(cmd) {
```

```rust
// Line 106  
task::spawn_blocking(move || {
    let mut buf = [0u8; 8192];
```

**Analysis:** According to CLAUDE.md:
- ❌ NEVER expose spawn_blocking to client interfaces
- ✅ Hide async complexity behind channels and task spawns
- ✅ Provide synchronous interfaces with .await() called internally

The Terminal implementation exposes blocking operations through spawn_blocking tasks. This violates the "Hidden Box/Pin" principle.

**Resolution - Refactor to Hide Async Complexity:**

1. **Create Clean Async Interface**
   ```rust
   // Terminal should provide clean async methods
   pub async fn init(&mut self, cmd: Command) -> Result<()> {
       // Internally spawn tasks, but hide from caller
   }
   
   pub async fn read_output(&self) -> Result<Bytes> {
       // Use channels internally
   }
   ```

2. **Use Channel-Based Architecture**
   - Create internal channel for PTY output: `mpsc::unbounded_channel<Bytes>()`
   - Spawn background tasks that feed the channel
   - Public API reads from channel with `.await`
   - Hide all spawn_blocking calls inside private methods

3. **Implement Internal Task Management**
   ```rust
   struct Terminal {
       output_rx: mpsc::UnboundedReceiver<Bytes>,
       _pty_tasks: Vec<JoinHandle<()>>, // Keep handles to ensure cleanup
   }
   
   async fn spawn_pty_reader(/* ... */) -> mpsc::UnboundedReceiver<Bytes> {
       let (tx, rx) = mpsc::unbounded_channel();
       
       tokio::task::spawn_blocking(move || {
           // Blocking PTY read loop
           // Send to channel
       });
       
       rx
   }
   ```

4. **Update Public API**
   - All public methods should be async without spawn_blocking in signatures
   - Users call `.await` on Terminal methods
   - Terminal handles all blocking I/O internally via channels
   - Clean shutdown: drop tasks on Terminal drop

**Technical Notes:**
PTY operations are inherently blocking, but this complexity must be hidden. The Terminal should present a clean async API using channels internally. This follows the "Hidden Box/Pin" principle: complex async/blocking operations hidden behind simple awaitable interfaces.

**Decomposition Opportunity:**
When refactoring terminal.rs (371 lines), extract:
- `src/executor/terminal/pty.rs` - PTY management and blocking I/O
- `src/executor/terminal/reader.rs` - Async reader implementation
- `src/executor/terminal/writer.rs` - Async writer implementation
- `src/executor/terminal/parser.rs` - Terminal parsing integration

---

## 2. FILES REQUIRING DECOMPOSITION (>300 lines)

### 2.1 Completion Manager - 1106 Lines (CRITICAL)
**File:** `src/components/completion_manager.rs`  
**Current Structure:** Single monolithic file with UI, state, dialogs, and item management

**Decomposition Plan:**

```
src/components/completion_manager/
├── mod.rs          (100 lines) - Public API, main struct, initialization
├── types.rs        (80 lines)  - Tab, Dialog, CompletionItem, ItemSource enums
├── state.rs        (120 lines) - State management, selection, visibility
├── dialog.rs       (200 lines) - Dialog handling (Add, Save, Help, Error)
├── rendering.rs    (350 lines) - UI rendering (tabs, lists, dialogs)
└── items.rs        (250 lines) - Item management (add/remove/list/save)
```

**Detailed Module Responsibilities:**

**mod.rs** - Main struct and public interface
- `pub struct CompletionManager` with fields
- `impl CompletionManager` constructor
- Public methods: `toggle()`, `is_visible()`, `handle_input()`
- Re-exports from submodules
- Integration with Component trait

**types.rs** - Type definitions
- `enum Tab { Commands, Keywords }`
- `enum Dialog { Add, Save, Help, Error }`
- `enum CompletionItem { Category, Command, Keyword }`
- `enum ItemSource { Internal, Profile, Config, Runtime }`
- All associated impl blocks for Display, etc.

**state.rs** - State management
- Selection management: `next()`, `previous()`, `selected_item()`
- Visibility management: `show()`, `hide()`
- Tab switching: `switch_tab()`, `current_tab()`
- Navigation: `page_up()`, `page_down()`, `to_top()`, `to_bottom()`
- Filtering and searching

**dialog.rs** - Dialog lifecycle and handling
- `fn open_add_dialog(tab: Tab)`
- `fn open_save_dialog()`
- `fn open_help_dialog()`
- `fn show_error(message: String)`
- `fn handle_dialog_input(key: KeyEvent)`
- `fn close_dialog()`
- Dialog-specific logic and validation

**rendering.rs** - All UI rendering
- `fn render_tabs(frame, area, active_tab)`
- `fn render_item_list(frame, area, items, selected)`
- `fn render_dialog(frame, dialog)`
- `fn render_help_text(frame, area)`
- `fn render_footer(frame, area)`
- Style application and layout

**items.rs** - Item management operations
- `fn add_command(name: String) -> Result<()>`
- `fn remove_command(name: String) -> Result<()>`
- `fn add_keyword(name: String) -> Result<()>`
- `fn remove_keyword(name: String) -> Result<()>`
- `fn get_all_items() -> Vec<CompletionItem>`
- `fn save_changes() -> Result<()>`
- Diff tracking and config persistence

**Migration Steps:**
1. Create directory `src/components/completion_manager/`
2. Create all submodule files with proper module declarations
3. Move type definitions to `types.rs`
4. Extract rendering functions to `rendering.rs`
5. Move state management to `state.rs`
6. Extract dialog handling to `dialog.rs`
7. Move item operations to `items.rs`
8. Keep main struct and public API in `mod.rs`
9. Update all imports throughout codebase
10. Verify compilation: `cargo check --message-format short --quiet`
11. Run tests: `cargo nextest run`

---

### 2.2 App Module - 992 Lines (CRITICAL)
**File:** `src/app/mod.rs`  
**Current Structure:** Monolithic file with app state, events, jobs, actions, keybindings

**Decomposition Plan:**

```
src/app/
├── mod.rs          (150 lines) - Main App struct, public API, initialization  
├── state.rs        (100 lines) - App state management
├── events.rs       (200 lines) - Event handling (keyboard, mouse)
├── jobs.rs         (200 lines) - Job execution and management
├── actions.rs      (180 lines) - Action handling logic
├── keybindings.rs  (100 lines) - Keybinding resolution (NO hardcoded fallback!)
└── session.rs      (60 lines)  - Session management
```

**Detailed Module Responsibilities:**

**mod.rs** - Main application struct and initialization
- `pub struct App` with all fields
- `impl App::new(config)` - initialization
- `impl App::run()` - main loop setup
- Public API methods
- Component management
- Re-exports from submodules

**state.rs** - Application state management
- State updates: `set_mode()`, `toggle_view()`, `update_completions()`
- History management: `add_to_history()`, `get_history()`, `clear_history()`
- View state: `current_mode()`, `should_show_help()`, `is_unified_view()`
- Config updates and persistence

**events.rs** - Event processing
- `fn handle_event(event: Event) -> Result<()>`
- `fn handle_key_event(key: KeyEvent) -> Result<()>`
- `fn handle_mouse_event(mouse: MouseEvent) -> Result<()>` (FULL IMPLEMENTATION)
- `fn handle_tick_event() -> Result<()>`
- Event routing and action conversion

**jobs.rs** - Job and command execution
- `fn run_command(cmd: String) -> Result<()>`
- `fn create_session() -> Result<String>`
- `fn send_to_session(session_id, input) -> Result<()>`
- `fn get_job_info(job_id) -> Option<JobInfo>`
- `fn list_jobs() -> Vec<JobInfo>`
- Job lifecycle management

**actions.rs** - Action handling
- `fn handle_action(action: Action) -> Result<()>`
- Implement all action types: Quit, ScrollUp, ScrollDown, ToggleView, etc.
- Action validation and execution
- State transitions triggered by actions

**keybindings.rs** - Keybinding resolution
- `fn resolve_keybinding(mode: Mode, key: KeyEvent) -> Option<Action>`
- Config-driven lookup ONLY
- NO hardcoded fallbacks
- Validation of keybinding conflicts

**session.rs** - Session configuration
- `fn update_session_env(key, value) -> Result<()>`
- `fn update_session_cwd(path) -> Result<()>`
- `fn save_session_config() -> Result<()>`
- `fn load_session_config() -> Result<SessionConfig>`

**Migration Steps:**
1. Create all module files in `src/app/`
2. Extract keybinding resolution to `keybindings.rs` (removing hardcoded fallback)
3. Move event handling to `events.rs` (implementing full mouse support)
4. Extract job management to `jobs.rs`
5. Move action handling to `actions.rs`
6. Extract state management to `state.rs`
7. Keep App struct and initialization in `mod.rs`
8. Update imports across codebase
9. Verify: `cargo check --message-format short --quiet`
10. Test: `cargo nextest run`

---

### 2.3 Job Runner - 514 Lines
**File:** `src/executor/job_runner.rs`

**Decomposition Plan:**

```
src/executor/job_runner/
├── mod.rs          (150 lines) - Main JobRunner struct, public API
├── jobs.rs         (150 lines) - Individual job management
├── sessions.rs     (120 lines) - Session creation and management  
└── events.rs       (90 lines)  - Event handling and distribution
```

**Detailed Module Responsibilities:**

**mod.rs** - Core job runner
- `pub struct JobRunner`
- Constructor and initialization
- Public API: `run_command()`, `create_session()`, etc.
- OSC 133 marker constants (keep here as they're protocol-level)

**jobs.rs** - Job management
- Job creation and tracking
- Job lifecycle: start, run, complete, error
- Job history management
- Exit code extraction
- Job info queries

**sessions.rs** - Persistent session management
- Session creation with unique IDs
- Session-to-job mapping
- Session input routing
- Session cleanup

**events.rs** - Event system
- JobEvent type and handling
- Event channel management
- Event distribution to subscribers
- Output buffering and streaming

---

### 2.4 Completion Module - 475 Lines
**File:** `src/app/completion.rs`

**Decomposition Plan:**

```
src/app/completion/
├── mod.rs              (80 lines)  - Trait definitions and re-exports
├── basic.rs            (150 lines) - BasicCompletionProvider
├── filesystem.rs       (120 lines) - FileSystemCompletionProvider
├── composite.rs        (100 lines) - CompositeCompletionProvider
└── profiles.rs         (100 lines) - Profile loading (minimal, docker, etc.)
```

**Detailed Module Responsibilities:**

**mod.rs** - Core trait and types
- `trait CompletionProvider`
- `pub type Completions = Vec<String>`
- Re-export all provider types
- Profile enum definition

**basic.rs** - Basic command/keyword completion
- `struct BasicCompletionProvider`
- Command set management
- Keyword set management
- Prefix matching logic
- Runtime addition/removal

**filesystem.rs** - File path completion
- `struct FileSystemCompletionProvider`
- Path parsing and expansion
- Directory traversal
- File filtering
- Relative/absolute path handling

**composite.rs** - Provider composition
- `struct CompositeCompletionProvider`
- Multi-provider coordination
- Result merging and deduplication
- Provider priority management

**profiles.rs** - Profile system
- Profile definitions (minimal, docker, git, rust, python)
- Profile loading logic
- Profile switching
- Custom profile support

---

### 2.5 Commands Module - 464 Lines
**File:** `src/app/commands.rs`

**Decomposition Plan:**

```
src/app/commands/
├── mod.rs          (80 lines)  - Command routing and types
├── builtin.rs      (120 lines) - Built-in commands (/help, /quit, etc.)
├── completion.rs   (100 lines) - Completion management commands
├── session.rs      (120 lines) - Session management commands
└── result.rs       (80 lines)  - CommandResult and CommandStatus types
```

**Detailed Module Responsibilities:**

**mod.rs** - Command processing entry point
- `fn process_slash_command(command: &str, app: &App) -> CommandResult`
- Command parsing and routing
- Re-exports

**builtin.rs** - Core built-in commands
- `/help`, `/quit`, `/clear`
- `/jobs`, `/logs`, `/repl`
- View switching logic

**completion.rs** - Completion commands
- `/addcmd`, `/rmcmd`, `/listcmds`
- `/addkw`, `/rmkw`, `/listkws`
- Integration with CompletionProvider

**session.rs** - Session commands
- `/session-env`, `/session-cwd`
- `/session-save`, `/session-load`, `/session-info`
- SessionConfig manipulation

**result.rs** - Result types
- `enum CommandResult`
- `enum CommandStatus`
- Result builders and helpers

---

### 2.6 Config Module - 434 Lines
**File:** `src/config.rs`

**Decomposition Plan:**

```
src/config/
├── mod.rs          (100 lines) - Main Config struct and loading
├── keybindings.rs  (120 lines) - Keybinding parsing and structures
├── styles.rs       (100 lines) - Style configuration and application
├── completion.rs   (80 lines)  - Completion configuration
└── validation.rs   (80 lines)  - Config validation (NEW - for keybinding checks)
```

**Detailed Module Responsibilities:**

**mod.rs** - Core configuration
- `pub struct Config`
- Config file loading
- Environment variable handling
- Default config inclusion
- Directory resolution

**keybindings.rs** - Keybinding system
- `KeyBindings` type
- Key sequence parsing
- Modifier parsing
- Action mapping
- Keybinding conflicts detection

**styles.rs** - Style management
- `Styles` type
- Mode-specific styles
- Style parsing from config
- Color and modifier handling
- Theme support

**completion.rs** - Completion config
- `CompletionConfig` struct
- Profile management
- Custom command sets
- Additional commands/keywords
- Filesystem base path

**validation.rs** - Configuration validation (NEW)
- Required keybinding validation
- Style completeness checks
- Path validation
- Profile validation
- Error reporting

---

### 2.7 Job View - 387 Lines
**File:** `src/components/job_view.rs`

**Decomposition Plan:**

```
src/components/job_view/
├── mod.rs          (100 lines) - Main JobView component
├── rendering.rs    (180 lines) - UI rendering logic
└── state.rs        (100 lines) - View state management
```

---

### 2.8 Terminal - 371 Lines
**File:** `src/executor/terminal.rs`

**Decomposition Plan:**

```
src/executor/terminal/
├── mod.rs          (100 lines) - Main Terminal struct and public API
├── pty.rs          (120 lines) - PTY management and blocking I/O (spawn_blocking here)
├── reader.rs       (80 lines)  - Async reader implementation
└── parser.rs       (70 lines)  - Terminal parsing integration
```

**Note:** This decomposition complements fixing the spawn_blocking violation (see 1.4)

---

### 2.9 Pseudo Terminal - 358 Lines
**File:** `src/ui/pseudo_terminal.rs`

**Decomposition Plan:**

```
src/ui/pseudo_terminal/
├── mod.rs          (100 lines) - Main PseudoTerminal struct
├── screen.rs       (120 lines) - Screen buffer management
└── cursor.rs       (80 lines)  - Cursor positioning and state
```

---

### 2.10 TUI - 352 Lines
**File:** `src/tui.rs`

**Decomposition Plan:**

```
src/tui/
├── mod.rs          (100 lines) - Main Tui struct and lifecycle
├── events.rs       (120 lines) - Event loop and handling
└── rendering.rs    (130 lines) - Frame rendering and layout
```

---

### 2.11 Unified View - 311 Lines
**File:** `src/components/unified_view.rs`

**Decomposition Plan:**

```
src/components/unified_view/
├── mod.rs          (100 lines) - Main UnifiedView component
├── rendering.rs    (140 lines) - UI rendering logic
└── scrolling.rs    (70 lines)  - Scroll state management
```

---

## 3. FALSE POSITIVES

### 3.1 "fix" Comments in Multiple Files
**Files:** Various (executor/job_runner.rs:35, executor/terminal.rs:219,225,227, components/completion_manager.rs:683,684,689,743,746, config.rs:220,285,286,294,296, app/completion.rs:246,375,376,379,380,389)

**Analysis:** These are comment labels/markers, not violations. They appear to be part of comment blocks describing what code does (e.g., "fix: line ending", "prefix fix"). These are descriptive, not indicating incomplete implementation.

**Action:** No changes needed. These are legitimate uses in documentation.

---

### 3.2 "fallback" in Legitimate Context
**Files:** executor/job_runner.rs:510, config.rs:133, components/unified_view.rs:251

**Analysis:** These are legitimate fallback logic with proper implementation:
- job_runner.rs:510 - Fallback format when OSC marker not found (legitimate)
- config.rs:133 - `get_style_or()` method providing default value (legitimate)
- unified_view.rs:251 - Fallback rendering path (legitimate)

**Action:** No changes needed. These are proper design patterns.

---

## 4. SUMMARY

### Critical Items (Must Fix):
1. ✅ Remove "for now" comments (2 locations)
2. ✅ Implement full mouse event handling with click-to-select
3. ✅ Remove hardcoded keybinding fallback, make fully config-driven
4. ✅ Refactor Terminal to hide spawn_blocking behind clean async API
5. ✅ Decompose completion_manager.rs (1106 lines → 6 modules)
6. ✅ Decompose app/mod.rs (992 lines → 7 modules)

### High Priority Items:
7. ✅ Decompose executor/job_runner.rs (514 lines → 4 modules)
8. ✅ Decompose app/completion.rs (475 lines → 5 modules)
9. ✅ Decompose app/commands.rs (464 lines → 5 modules)
10. ✅ Decompose config.rs (434 lines → 5 modules, add validation)

### Medium Priority Items:
11. ✅ Decompose remaining files >300 lines (6 additional files)

### Validation:
- ✅ No unwrap() or expect() found in src/ (GOOD!)
- ✅ No embedded tests in src/ (GOOD!)
- ✅ All violations documented with precise remediation

---

## 5. EXECUTION PRIORITY

**Phase 1: Non-Production Code Elimination**
1. Fix comment language (30 min)
2. Implement mouse handling (4 hours)
3. Remove keybinding fallback (2 hours)
4. Refactor Terminal async (4 hours)

**Phase 2: Critical Decompositions**
5. Decompose completion_manager.rs (6 hours)
6. Decompose app/mod.rs (8 hours)

**Phase 3: High Priority Decompositions**
7. Decompose job_runner.rs (4 hours)
8. Decompose completion.rs (3 hours)
9. Decompose commands.rs (3 hours)
10. Decompose config.rs (4 hours)

**Phase 4: Remaining Decompositions**
11. Decompose 6 remaining files (12 hours)

**Total Estimated Effort:** ~50 hours of focused refactoring

---

## 6. VALIDATION CHECKLIST

After each change:
- [ ] `cargo fmt` (format code)
- [ ] `cargo check --message-format short --quiet` (no warnings)
- [ ] `cargo clippy -- -D warnings` (no clippy warnings)
- [ ] `cargo nextest run` (all tests pass)
- [ ] `cargo build --release` (production build succeeds)
- [ ] Manual smoke testing of affected features

---

*Document generated via comprehensive codebase analysis*  
*Zero tolerance for non-production code patterns*  
*All decompositions designed for <300 line files with clear separation of concerns*
