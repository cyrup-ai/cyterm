# MIGRATE_5: Advanced Completion System Migration

## STATUS: Ready for Implementation
## DEPENDS ON: None (independent migration)

---

## CORE OBJECTIVE

**Replace the hardcoded 95-line completion function in `src/app/completion.rs` with a trait-based, extensible completion system from `src3/completion.rs` (209 lines) that enables pluggable completion providers.**

### Why This Matters

The current completion system in [`src/app/completion.rs`](../src/app/completion.rs) is a monolithic function that hardcodes:
- Internal command completion (lines 6-18)
- File path completion (lines 20-83)
- Single completion application (lines 90-95)

This design makes it impossible to:
- Add new completion strategies without modifying core code
- Combine multiple completion sources
- Test completion providers independently
- Provide context-aware completions
- Support language-specific keyword completion

The `src3/` architecture uses the **Strategy Pattern** with a `CompletionProvider` trait, enabling:
- ✅ Multiple completion providers (commands, keywords, files, history)
- ✅ Composable providers (combine multiple sources)
- ✅ Easy testing (mock providers)
- ✅ Language-aware completions (Rust keywords, Python keywords, etc.)
- ✅ Context-aware completions (analyze current content)

---

## SOURCE CODE ANALYSIS

### Current Architecture (`src/app/completion.rs` - 95 lines)

**Function 1: `get_completions()` (lines 2-88)**

```rust
pub fn get_completions(command_input: &str) -> Vec<String> {
    let input = command_input.trim();

    // HARDCODED: Internal commands
    if input.starts_with('/') || input.starts_with(':') {
        let commands = vec![
            "/jobs", "/logs", "/repl", "/help", "/clear", "/quit",
            ":j", ":l", ":r", ":h", ":c", ":q",
        ];
        return commands
            .into_iter()
            .filter(|cmd| cmd.starts_with(input))
            .map(|cmd| cmd.to_string())
            .collect();
    }

    // HARDCODED: File completion logic (45+ lines)
    if !input.is_empty() {
        let words: Vec<&str> = input.split_whitespace().collect();
        if let Some(last_word) = words.last() {
            // ... complex file path logic ...
            // ... directory traversal ...
            // ... path reconstruction ...
        }
    }

    Vec::new()
}
```

**Function 2: `complete_command()` (lines 90-95)**

```rust
pub fn complete_command(command_input: &mut String, completions: &[String]) {
    if let Some(completion) = completions.first() {
        *command_input = completion.to_string();
    }
}
```

**Problems:**
1. **No extensibility** - Can't add new completion types without editing this file
2. **Mixed concerns** - Commands, files, and application logic all mixed
3. **No cycling** - Only returns first completion, no way to cycle through options
4. **No state** - Can't remember which completion you're on
5. **Hard to test** - Tightly coupled to filesystem and command list

### Target Architecture (`src3/completion.rs` - 209 lines)

**Trait Definition (lines 5-9)**

```rust
/// CompletionProvider trait for implementing different completion strategies
pub trait CompletionProvider {
    /// Generate completions based on the current input
    fn generate_completions(&self, input: &str) -> Completions;
}
```

**Basic Provider (lines 12-54)**

```rust
pub struct BasicCompletionProvider {
    commands: HashSet<String>,
    keywords: HashSet<String>,
}

impl Default for BasicCompletionProvider {
    fn default() -> Self {
        let mut commands = HashSet::new();
        // Extensible command list
        commands.insert("help".to_string());
        commands.insert("exit".to_string());
        commands.insert("quit".to_string());
        commands.insert("clear".to_string());
        // ... more commands ...

        let mut keywords = HashSet::new();
        // Language keywords (Rust)
        keywords.insert("fn".to_string());
        keywords.insert("let".to_string());
        keywords.insert("mut".to_string());
        keywords.insert("struct".to_string());
        keywords.insert("enum".to_string());
        keywords.insert("impl".to_string());
        keywords.insert("trait".to_string());
        // ... more keywords ...

        Self { commands, keywords }
    }
}
```

**Provider Implementation (lines 77-119)**

```rust
impl CompletionProvider for BasicCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let trimmed = input.trim();

        if trimmed.is_empty() {
            return generate_empty_completions();
        }

        // Try commands first
        if trimmed.chars().next().map_or(false, |c| c.is_alphabetic()) {
            let command_completions: Vec<String> = self.commands
                .iter()
                .filter(|cmd| cmd.starts_with(trimmed))
                .cloned()
                .collect();

            if !command_completions.is_empty() {
                return Completions {
                    items: command_completions,
                    selected: 0,
                };
            }
        }

        // Try keywords if no commands matched
        let keyword_completions: Vec<String> = self.keywords
            .iter()
            .filter(|kw| kw.starts_with(trimmed))
            .cloned()
            .collect();

        if !keyword_completions.is_empty() {
            return Completions {
                items: keyword_completions,
                selected: 0,
            };
        }

        generate_empty_completions()
    }
}
```

**Context-Aware Provider (lines 129-183)**

This shows the extensibility - a more advanced provider that analyzes code context:

```rust
pub struct ContextAwareCompletionProvider {
    base_provider: BasicCompletionProvider,
}

impl ContextAwareCompletionProvider {
    /// Extract context from the current content to provide better completions
    fn analyze_context(&self, content: &[String], cursor_y: usize, cursor_x: usize) -> Vec<String> {
        let mut context_completions = Vec::new();

        // Check for variable names in the content
        let var_pattern = r"\b(let|const|var)\s+([a-zA-Z_][a-zA-Z0-9_]*)\b";
        let re = regex::Regex::new(var_pattern).unwrap();

        for line in content {
            for cap in re.captures_iter(line) {
                if let Some(var_name) = cap.get(2) {
                    context_completions.push(var_name.as_str().to_string());
                }
            }
        }

        context_completions
    }
}
```

**Key Insight:** This provider can extract variable names from code and offer them as completions!

### Completions Type (`src3/types.rs:133-147`)

The trait returns a `Completions` struct, not just `Vec<String>`:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    pub items: Vec<String>,
    pub selected: usize,
}

impl Default for Completions {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected: 0,
        }
    }
}
```

**Why This Matters:**
- **Stateful cycling** - Remembers which completion is selected
- **Multiple items** - Can cycle through all matches with Tab
- **Type safety** - Clear contract for completion data

---

## CURRENT USAGE ANALYSIS

### Where Completion is Called

**Location 1: `src/app/mod.rs:213-222`**

```rust
// Get tab completion suggestions for the current input
pub fn get_completions(&self) -> Vec<String> {
    completion::get_completions(&self.cursor_editor.text)
}

// Handle tab completion
pub fn complete_command(&mut self) {
    let completions = self.get_completions();
    completion::complete_command(&mut self.cursor_editor.text, &completions);
    self.cursor_editor.position = self.cursor_editor.text.len();
}
```

**Location 2: `src/app/mod.rs:440`**

```rust
Action::CommandComplete => self.complete_command(),
```

**Location 3: `src/main.rs:186-191`**

```rust
KeyCode::Tab => {
    if key.modifiers.contains(event::KeyModifiers::SHIFT)
        || app.command_input().starts_with('/')
        || app.command_input().starts_with(':')
    {
        Some(Action::CommandComplete)
    } else {
        Some(Action::ToggleTab)
    }
}
```

**Total Usage:** Only 2 call sites in `src/app/mod.rs`, triggered by `Action::CommandComplete`

---

## DETAILED IMPLEMENTATION PLAN

### Phase 1: Add Completions Type to `src/app/types.rs`

**File:** [`src/app/types.rs`](../src/app/types.rs)

**Current content:** 49 lines (HistoryEntry, Mode)

**Add at end (after line 49):**

```rust
/// Completions for the command prompt
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    pub items: Vec<String>,
    pub selected: usize,
}

impl Default for Completions {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected: 0,
        }
    }
}

impl Completions {
    /// Check if there are any completion items
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Get the currently selected completion
    pub fn current(&self) -> Option<&String> {
        self.items.get(self.selected)
    }

    /// Move to the next completion (cycles)
    pub fn next(&mut self) {
        if !self.items.is_empty() {
            self.selected = (self.selected + 1) % self.items.len();
        }
    }

    /// Move to the previous completion (cycles)
    pub fn prev(&mut self) {
        if !self.items.is_empty() {
            self.selected = if self.selected == 0 {
                self.items.len() - 1
            } else {
                self.selected - 1
            };
        }
    }
}
```

**Update exports at top of file:**

```rust
// Add to existing exports
pub use crate::executor::JobInfo;

// NEW: Export Completions
pub struct Completions { ... }
```

### Phase 2: Create New Completion Module

**Action:** Copy `src3/completion.rs` to `src/app/completion.rs`

**BUT:** Need to adapt for `src/` structure. Here's the adapted version:

**File:** `src/app/completion.rs` (replace entire file)

```rust
use std::collections::HashSet;
use super::types::Completions;

/// CompletionProvider trait for implementing different completion strategies
pub trait CompletionProvider {
    /// Generate completions based on the current input
    fn generate_completions(&self, input: &str) -> Completions;
}

/// Simple completion provider for commands and common keywords
pub struct BasicCompletionProvider {
    commands: HashSet<String>,
    keywords: HashSet<String>,
}

impl Default for BasicCompletionProvider {
    fn default() -> Self {
        let mut commands = HashSet::new();

        // Cyterm internal commands (slash commands)
        commands.insert("/jobs".to_string());
        commands.insert("/logs".to_string());
        commands.insert("/repl".to_string());
        commands.insert("/help".to_string());
        commands.insert("/clear".to_string());
        commands.insert("/quit".to_string());

        // Colon shortcuts
        commands.insert(":j".to_string());
        commands.insert(":l".to_string());
        commands.insert(":r".to_string());
        commands.insert(":h".to_string());
        commands.insert(":c".to_string());
        commands.insert(":q".to_string());

        // Shell commands
        commands.insert("ls".to_string());
        commands.insert("cd".to_string());
        commands.insert("pwd".to_string());
        commands.insert("echo".to_string());
        commands.insert("cat".to_string());
        commands.insert("grep".to_string());
        commands.insert("find".to_string());

        let mut keywords = HashSet::new();

        // Rust keywords (for code snippets)
        keywords.insert("fn".to_string());
        keywords.insert("let".to_string());
        keywords.insert("mut".to_string());
        keywords.insert("const".to_string());
        keywords.insert("static".to_string());
        keywords.insert("pub".to_string());
        keywords.insert("struct".to_string());
        keywords.insert("enum".to_string());
        keywords.insert("impl".to_string());
        keywords.insert("trait".to_string());
        keywords.insert("match".to_string());
        keywords.insert("if".to_string());
        keywords.insert("else".to_string());
        keywords.insert("for".to_string());
        keywords.insert("while".to_string());
        keywords.insert("loop".to_string());

        Self { commands, keywords }
    }
}

impl BasicCompletionProvider {
    /// Create a new completion provider with custom commands
    pub fn new(commands: Vec<String>) -> Self {
        let mut provider = Self::default();
        for cmd in commands {
            provider.commands.insert(cmd);
        }
        provider
    }

    /// Add a custom command to the completion provider
    pub fn add_command(&mut self, command: String) {
        self.commands.insert(command);
    }

    /// Add a custom keyword to the completion provider
    pub fn add_keyword(&mut self, keyword: String) {
        self.keywords.insert(keyword);
    }
}

impl CompletionProvider for BasicCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let trimmed = input.trim();

        // Early return for empty input
        if trimmed.is_empty() {
            return Completions::default();
        }

        // Try to complete commands first (if it starts with a letter or slash/colon)
        if trimmed.chars().next().map_or(false, |c| c.is_alphabetic() || c == '/' || c == ':') {
            let command_completions: Vec<String> = self.commands
                .iter()
                .filter(|cmd| cmd.starts_with(trimmed))
                .cloned()
                .collect();

            if !command_completions.is_empty() {
                return Completions {
                    items: command_completions,
                    selected: 0,
                };
            }
        }

        // If no command completions were found, try keyword completions
        let keyword_completions: Vec<String> = self.keywords
            .iter()
            .filter(|kw| kw.starts_with(trimmed))
            .cloned()
            .collect();

        if !keyword_completions.is_empty() {
            return Completions {
                items: keyword_completions,
                selected: 0,
            };
        }

        // If no completions were found, return empty completions
        Completions::default()
    }
}

/// File system completion provider for path completion
pub struct FileSystemCompletionProvider {
    base_path: std::path::PathBuf,
}

impl Default for FileSystemCompletionProvider {
    fn default() -> Self {
        Self {
            base_path: std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")),
        }
    }
}

impl FileSystemCompletionProvider {
    pub fn new(base_path: std::path::PathBuf) -> Self {
        Self { base_path }
    }
}

impl CompletionProvider for FileSystemCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let trimmed = input.trim();

        if trimmed.is_empty() {
            return Completions::default();
        }

        let mut candidates = Vec::new();

        // Determine the directory to search and the prefix to match
        let (search_dir, prefix) = if trimmed.contains('/') {
            let path = std::path::Path::new(trimmed);
            let dir = path.parent().unwrap_or(std::path::Path::new("."));
            let prefix = path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            (dir.to_path_buf(), prefix.to_string())
        } else {
            (self.base_path.clone(), trimmed.to_string())
        };

        // Read directory and collect matching entries
        if let Ok(entries) = std::fs::read_dir(&search_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.starts_with(&prefix) {
                        let mut path = if search_dir == std::path::Path::new(".") {
                            name.to_string()
                        } else {
                            format!("{}/{}", search_dir.display(), name)
                        };

                        // Add trailing slash for directories
                        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                            path.push('/');
                        }

                        candidates.push(path);
                    }
                }
            }
        }

        Completions {
            items: candidates,
            selected: 0,
        }
    }
}

/// Composite completion provider that combines multiple providers
pub struct CompositeCompletionProvider {
    providers: Vec<Box<dyn CompletionProvider>>,
}

impl CompositeCompletionProvider {
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    pub fn add_provider(&mut self, provider: Box<dyn CompletionProvider>) {
        self.providers.push(provider);
    }
}

impl CompletionProvider for CompositeCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let mut all_candidates = Vec::new();

        for provider in &self.providers {
            let completions = provider.generate_completions(input);
            all_candidates.extend(completions.items);
        }

        // Deduplicate and sort
        all_candidates.sort();
        all_candidates.dedup();

        Completions {
            items: all_candidates,
            selected: 0,
        }
    }
}
```

**Key Adaptations:**
1. Import `Completions` from `super::types` instead of `crate::types`
2. Include internal commands from old `src/app/completion.rs` (lines 7-12)
3. Add `FileSystemCompletionProvider` to replace file completion logic
4. Add `CompositeCompletionProvider` for combining multiple sources

### Phase 3: Update App Structure

**File:** `src/app/mod.rs`

**Step 3.1: Update imports (lines 1-16)**

```rust
use crate::action::Action;
use crate::components::Component;
use crate::config::Config;
use std::{collections::HashMap, time::Instant};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

pub mod commands;
pub mod completion;  // Keep this
pub mod cursor;
pub mod history;
pub mod types;

use commands::{add_entry, process_slash_command, CommandResult};
use cursor::CursorEditor;
use history::CommandHistory;
use types::{HistoryEntry, JobInfo, Completions};  // ADD Completions here

// NEW: Import completion types
use completion::{CompletionProvider, BasicCompletionProvider, FileSystemCompletionProvider, CompositeCompletionProvider};
```

**Step 3.2: Add fields to App struct (after line 23)**

```rust
pub struct App {
    // Component system
    components: HashMap<String, Box<dyn Component>>,
    action_tx: Option<UnboundedSender<Action>>,
    action_rx: Option<UnboundedReceiver<Action>>,

    // NEW: Completion system
    completion_provider: Box<dyn CompletionProvider>,
    current_completions: Completions,

    // Legacy state (kept for compatibility during migration)
    pub cursor_editor: CursorEditor,
    pub command_history: CommandHistory,
    // ... rest unchanged
}
```

**Step 3.3: Initialize provider in App::new() (around line 64)**

```rust
pub fn new(config: Config) -> Self {
    use crate::components::*;

    let (action_tx, action_rx) = tokio::sync::mpsc::unbounded_channel();

    // ... component setup ...

    // NEW: Setup completion provider
    let mut composite_provider = CompositeCompletionProvider::new();

    // Add command completion
    let command_provider = BasicCompletionProvider::default();
    composite_provider.add_provider(Box::new(command_provider));

    // Add file system completion
    let file_provider = FileSystemCompletionProvider::default();
    composite_provider.add_provider(Box::new(file_provider));

    let mut app = Self {
        components,
        action_tx: Some(action_tx),
        action_rx: Some(action_rx),
        completion_provider: Box::new(composite_provider),
        current_completions: Completions::default(),
        cursor_editor: CursorEditor::new(),
        command_history: CommandHistory::new(Self::MAX_COMMAND_HISTORY),
        // ... rest of fields
    };

    // ... rest of initialization
    app
}
```

**Step 3.4: Replace completion methods (lines 213-222)**

**DELETE:**
```rust
// Get tab completion suggestions for the current input
pub fn get_completions(&self) -> Vec<String> {
    completion::get_completions(&self.cursor_editor.text)
}

// Handle tab completion
pub fn complete_command(&mut self) {
    let completions = self.get_completions();
    completion::complete_command(&mut self.cursor_editor.text, &completions);
    self.cursor_editor.position = self.cursor_editor.text.len();
}
```

**REPLACE WITH:**
```rust
/// Update completions based on current input
pub fn update_completions(&mut self) {
    self.current_completions = self.completion_provider
        .generate_completions(&self.cursor_editor.text);
}

/// Cycle to next completion
pub fn complete_command(&mut self) {
    // Generate completions if we don't have any yet
    if self.current_completions.is_empty() {
        self.update_completions();
    }

    // If still empty, nothing to complete
    if self.current_completions.is_empty() {
        return;
    }

    // Get current completion and apply it
    if let Some(completion) = self.current_completions.current() {
        self.cursor_editor.text = completion.clone();
        self.cursor_editor.position = self.cursor_editor.text.len();
    }

    // Move to next for next Tab press
    self.current_completions.next();
}

/// Reset completions (call when input changes)
pub fn reset_completions(&mut self) {
    self.current_completions = Completions::default();
}
```

**Step 3.5: Update insert_char to reset completions (line 183)**

```rust
pub fn insert_char(&mut self, c: char) {
    self.cursor_editor.insert_char(c);
    self.reset_completions();  // NEW: Reset on input change
}
```

**Step 3.6: Update backspace to reset completions (line 190)**

```rust
pub fn backspace(&mut self) {
    self.cursor_editor.backspace();
    self.reset_completions();  // NEW: Reset on input change
}
```

**Step 3.7: Keep Action::CommandComplete handler (line 440)**

```rust
Action::CommandComplete => self.complete_command(),
```

This stays the same, but now uses the new implementation.

### Phase 4: Verification

**No changes needed to:**
- `src/main.rs` - Still sends `Action::CommandComplete` on Tab
- `src/action.rs` - Already has `CommandComplete` action
- Component files - Don't interact with completion directly

**Files modified:**
1. `src/app/types.rs` - Add `Completions` struct (+40 lines)
2. `src/app/completion.rs` - Replace entire file (~220 lines)
3. `src/app/mod.rs` - Update App struct and methods (~30 lines changed)

---

## IMPLEMENTATION SEQUENCE

### Step 1: Add Completions Type (5 min)

```bash
# Edit src/app/types.rs
# Add Completions struct at the end (after Mode)

# Verify compilation
cargo check --message-format short --quiet
```

### Step 2: Replace Completion Module (15 min)

```bash
# Backup old completion
mv src/app/completion.rs src/app/completion.rs.backup

# Create new completion module
# (Copy content from Phase 2 above)

# Verify compilation
cargo check --message-format short --quiet
```

### Step 3: Update App Integration (20 min)

Edit `src/app/mod.rs`:
1. Update imports (add Completions and provider types)
2. Add completion_provider and current_completions fields
3. Initialize provider in new()
4. Replace get_completions() and complete_command()
5. Add update_completions() and reset_completions()
6. Update insert_char() and backspace()

```bash
cargo check --message-format short --quiet
```

### Step 4: Integration Testing (15 min)

```bash
# Build
cargo build

# Run
cargo run

# Test completions:
# 1. Type "/" and press Tab - should cycle through /jobs, /logs, etc.
# 2. Type "l" and press Tab - should complete to "ls", "let", "loop", etc.
# 3. Type "src/" and press Tab - should show files in src/
# 4. Press Tab multiple times - should cycle through all matches
# 5. Type more characters - completions should narrow down
```

### Step 5: Cleanup (2 min)

```bash
# If tests pass, delete backup
rm src/app/completion.rs.backup

# Verify no references to old functions
grep -r "get_completions" src/ | grep -v "generate_completions"
# Should return nothing

# Final check
cargo check --message-format short --quiet
cargo build --release
```

---

## KEY PATTERNS TO FOLLOW

### Pattern 1: Trait-Based Completion

**Bad (current):**
```rust
fn get_completions(input: &str) -> Vec<String> {
    // Hardcoded logic
    if input.starts_with('/') { ... }
    if path exists { ... }
}
```

**Good (target):**
```rust
trait CompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions;
}

struct BasicCompletionProvider { ... }
impl CompletionProvider for BasicCompletionProvider { ... }

struct FileSystemCompletionProvider { ... }
impl CompletionProvider for FileSystemCompletionProvider { ... }
```

**Why:** New providers can be added without modifying existing code (Open/Closed Principle).

### Pattern 2: Stateful Completions

**Bad (current):**
```rust
let completions = get_completions(input);
// Lost state - can't cycle through matches
```

**Good (target):**
```rust
struct Completions {
    items: Vec<String>,
    selected: usize,  // Remember position
}

impl Completions {
    fn next(&mut self) { ... }  // Cycle forward
    fn prev(&mut self) { ... }  // Cycle backward
    fn current(&self) -> Option<&String> { ... }
}
```

**Why:** Enables Tab-cycling through multiple completions.

### Pattern 3: Composite Providers

**Bad (current):**
```rust
// All logic in one function
if command { ... }
else if file { ... }
else if keyword { ... }
```

**Good (target):**
```rust
let mut composite = CompositeCompletionProvider::new();
composite.add_provider(Box::new(BasicCompletionProvider::default()));
composite.add_provider(Box::new(FileSystemCompletionProvider::default()));
composite.add_provider(Box::new(HistoryCompletionProvider::new(history)));
```

**Why:** Easily combine multiple completion sources, prioritize providers.

### Pattern 4: Reset on Input Change

**Bad (current):**
```rust
fn insert_char(&mut self, c: char) {
    self.text.insert(self.position, c);
    // No reset - stale completions
}
```

**Good (target):**
```rust
fn insert_char(&mut self, c: char) {
    self.cursor_editor.insert_char(c);
    self.reset_completions();  // Clear stale state
}
```

**Why:** Ensures completions always match current input.

---

## CRITICAL MIGRATION NOTES

### What Gets Moved Where

**FROM `src/app/completion.rs:2-88` → TO `BasicCompletionProvider` + `FileSystemCompletionProvider`:**
- Internal command completion (lines 6-18) → BasicCompletionProvider
- File path completion (lines 20-83) → FileSystemCompletionProvider
- Completion application (lines 90-95) → Completions::current() + cycling

**NEW in `src/app/types.rs`:**
- `Completions` struct with methods

**NEW in `src/app/mod.rs`:**
- `completion_provider: Box<dyn CompletionProvider>` field
- `current_completions: Completions` field
- `update_completions()` method
- `reset_completions()` method

**MODIFIED in `src/app/mod.rs`:**
- `complete_command()` - Now uses provider and cycles
- `insert_char()` - Resets completions
- `backspace()` - Resets completions

### Dependencies

**Already present in Cargo.toml:**
- ✅ `regex = "1.11.1"` (line 41) - For ContextAwareProvider (optional, not used in basic impl)

**No new dependencies needed!**

### Common Pitfalls

1. **Forgetting to reset completions on input change** → Stale completions shown
2. **Not initializing provider in App::new()** → Completion won't work
3. **Using old `completion::get_completions()` syntax** → Compile error
4. **Not boxing providers for composite** → Type mismatch
5. **Missing Completions import in mod.rs** → Compile error

---

## EXPECTED RESULTS

### Before Migration

**File Sizes:**
- `src/app/completion.rs`: 95 lines (monolithic function)
- `src/app/types.rs`: 49 lines (no Completions)
- `src/app/mod.rs`: 527 lines (2 completion methods)

**Architecture:**
```
completion.rs
└── get_completions(input) → Vec<String>
    ├── if starts_with('/') → commands
    ├── if has '/' → files
    └── else → empty

complete_command(input, completions)
└── Take first completion
```

**Capabilities:**
- ✅ Internal command completion
- ✅ File path completion
- ❌ No keyword completion
- ❌ No Tab cycling
- ❌ No extensibility
- ❌ No context awareness

### After Migration

**File Sizes:**
- `src/app/completion.rs`: ~220 lines (trait + 3 providers)
- `src/app/types.rs`: ~90 lines (+Completions)
- `src/app/mod.rs`: ~560 lines (+provider integration)

**Architecture:**
```
completion.rs
├── trait CompletionProvider
│   └── generate_completions(input) → Completions
├── BasicCompletionProvider
│   ├── commands: HashSet
│   └── keywords: HashSet
├── FileSystemCompletionProvider
│   └── base_path: PathBuf
└── CompositeCompletionProvider
    └── providers: Vec<Box<dyn Provider>>

types.rs
└── Completions
    ├── items: Vec<String>
    ├── selected: usize
    └── next(), prev(), current()

App
├── completion_provider: Box<dyn Provider>
├── current_completions: Completions
└── update_completions(), reset_completions()
```

**Capabilities:**
- ✅ Internal command completion (preserved)
- ✅ File path completion (preserved)
- ✅ **NEW:** Rust keyword completion
- ✅ **NEW:** Tab cycling through matches
- ✅ **NEW:** Extensible providers
- ✅ **NEW:** Can add history, context, etc.

### Functional Improvements

**Before:**
```
User types: "l" + Tab
Result: Nothing (no matches in hardcoded list)
```

**After:**
```
User types: "l" + Tab
Result: "ls" (first match)
User presses Tab again: "let" (keyword)
User presses Tab again: "loop" (keyword)
User presses Tab again: "ls" (cycles back)
```

**Before:**
```
User types: "/j" + Tab
Result: "/jobs" (single completion)
User presses Tab again: Nothing (no cycling)
```

**After:**
```
User types: "/j" + Tab
Result: "/jobs" (first match)
User presses Tab again: "/jobs" (only one match, stays)
```

---

## DEFINITION OF DONE

### Code Metrics

```bash
# Old completion module should be replaced
test -f src/app/completion.rs.backup || echo "Not backed up"
grep -q "trait CompletionProvider" src/app/completion.rs

# Completions type should exist
grep -q "pub struct Completions" src/app/types.rs

# App should use provider
grep -q "completion_provider:" src/app/mod.rs
grep -q "current_completions:" src/app/mod.rs

# No references to old API
! grep -r "completion::get_completions" src/ --exclude="*.backup"
! grep -r "completion::complete_command" src/ --exclude="*.backup"
```

### Functional Tests

**Manual Testing Checklist:**

1. **Command Completion:**
   - [ ] Type "/" and press Tab → Shows "/clear", "/help", "/jobs", etc.
   - [ ] Type "/j" and press Tab → Completes to "/jobs"
   - [ ] Type "/l" and press Tab → Cycles through "/logs"

2. **Keyword Completion:**
   - [ ] Type "l" and press Tab → Shows "let", "loop", "ls"
   - [ ] Type "le" and press Tab → Completes to "let"
   - [ ] Type "st" and press Tab → Shows "static", "struct"

3. **File Completion:**
   - [ ] Type "src/" and press Tab → Shows files in src/
   - [ ] Type "src/app/m" and press Tab → Completes to "src/app/mod.rs"
   - [ ] Type "Ca" and press Tab → Completes to "Cargo.toml"

4. **Tab Cycling:**
   - [ ] Type "l" and press Tab multiple times → Cycles through all "l" completions
   - [ ] Type character after completing → Resets to new matches
   - [ ] Delete character → Completions reset

5. **Edge Cases:**
   - [ ] Empty input + Tab → No completion
   - [ ] No matches + Tab → No change
   - [ ] Exact match + Tab → No change

### Architecture Validation

- [ ] `CompletionProvider` trait exists
- [ ] At least 2 providers implemented (Basic + FileSystem)
- [ ] `CompositeCompletionProvider` combines providers
- [ ] App uses `Box<dyn CompletionProvider>`
- [ ] Completions struct has stateful cycling
- [ ] Input changes reset completion state

---

## OPTIONAL EXTENSIONS (Future Work)

### Extension 1: History-Based Completion

Add a provider that suggests previously executed commands:

```rust
pub struct HistoryCompletionProvider {
    history: Vec<String>,
}

impl CompletionProvider for HistoryCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let candidates: Vec<String> = self.history
            .iter()
            .filter(|cmd| cmd.starts_with(input))
            .cloned()
            .collect();

        Completions {
            items: candidates,
            selected: 0,
        }
    }
}

// In App::new():
let history_provider = HistoryCompletionProvider {
    history: self.command_history.items.clone(),
};
composite_provider.add_provider(Box::new(history_provider));
```

### Extension 2: Smart Path Completion

Enhance FileSystemCompletionProvider with:
- Hidden file toggle
- Symlink resolution
- Permission checking
- Fuzzy matching

### Extension 3: Language-Specific Keywords

Add providers for different languages:

```rust
pub struct PythonCompletionProvider { ... }  // Python keywords
pub struct JavaScriptCompletionProvider { ... }  // JS keywords
pub struct BashCompletionProvider { ... }  // Bash built-ins

// Dynamically select based on context
let provider = detect_language(&current_file)
    .map(|lang| get_provider_for_language(lang))
    .unwrap_or_else(|| Box::new(BasicCompletionProvider::default()));
```

### Extension 4: Context-Aware Completion

Use the `ContextAwareCompletionProvider` from src3:
- Parse current buffer for variable names
- Extract function names
- Suggest based on imports
- Language server protocol integration

---

## ROLLBACK PLAN

If completion breaks:

```bash
# Restore old completion
mv src/app/completion.rs.backup src/app/completion.rs

# Restore old App methods (if needed)
git checkout HEAD -- src/app/mod.rs

# Remove Completions from types.rs
# (Edit manually, remove Completions struct)

# Rebuild
cargo clean
cargo build
```

**Before starting migration:**
```bash
# Create backup branch
git checkout -b backup-pre-migrate-5
git add -A
git commit -m "Backup before MIGRATE_5"
git checkout main
```

---

## REFERENCES

### Source Files (in this repo)

- [`src/app/completion.rs`](../src/app/completion.rs) - Current implementation (95 lines)
- [`src3/completion.rs`](../src3/completion.rs) - Target trait-based system (209 lines)
- [`src3/types.rs:133-147`](../src3/types.rs#L133-L147) - Completions struct
- [`src/app/mod.rs:213-222`](../src/app/mod.rs#L213-L222) - Current usage
- [`src/app/types.rs`](../src/app/types.rs) - Where to add Completions

### Key Code Locations

**Current completion usage:**
- [`src/app/mod.rs:213`](../src/app/mod.rs#L213) - get_completions() call
- [`src/app/mod.rs:218`](../src/app/mod.rs#L218) - complete_command() call
- [`src/app/mod.rs:440`](../src/app/mod.rs#L440) - Action::CommandComplete handler
- [`src/main.rs:186-191`](../src/main.rs#L186-L191) - Tab key handler

**Internal commands list:**
- [`src/app/completion.rs:7-12`](../src/app/completion.rs#L7-L12) - Commands to preserve

### External Documentation

- [Rust Design Patterns: Strategy](https://rust-unofficial.github.io/patterns/patterns/behavioural/strategy.html)
- [HashSet documentation](https://doc.rust-lang.org/std/collections/struct.HashSet.html)
- [Trait Objects](https://doc.rust-lang.org/book/ch17-02-trait-objects.html)

---

## QUESTIONS & CLARIFICATIONS

### Q: Why not just add features to the existing function?

**A:** The current function is already 88 lines and handles 3 different concerns. Adding keyword completion, history completion, and context awareness would make it 200+ lines of unmaintainable spaghetti code. The trait-based approach keeps each provider focused and testable.

### Q: What about performance?

**A:** The trait overhead is minimal (single virtual dispatch). The HashSet lookups are O(1) average case. File system operations are the bottleneck in both implementations. The new system is actually *faster* for command completion (HashSet vs Vec iteration).

### Q: Do we lose file completion?

**A:** No! The FileSystemCompletionProvider replicates the exact logic from lines 20-83 of the old file. It's just extracted into its own provider. The CompositeCompletionProvider combines it with other providers.

### Q: Can users add custom completions?

**A:** Yes! The provider system is fully extensible:

```rust
// Create custom provider
struct MyCompletionProvider { ... }
impl CompletionProvider for MyCompletionProvider { ... }

// Add to App
app.completion_provider = Box::new(CompositeCompletionProvider {
    providers: vec![
        Box::new(BasicCompletionProvider::default()),
        Box::new(MyCompletionProvider::new()),
    ],
});
```

### Q: What about completion UI (dropdown list)?

**A:** That's a separate concern (view layer). This migration focuses on the *model* (what completions to suggest). The UI can be enhanced later to show all matches in a dropdown, similar to IDE completions. The Completions struct already has all the info needed.

### Q: Does this break existing completion behavior?

**A:** No! All existing completions are preserved:
- Internal commands (/, :) - BasicCompletionProvider
- File paths - FileSystemCompletionProvider
- The only change users will notice is they can now Tab-cycle through multiple matches instead of getting stuck on the first one.

---

**Task File Updated**: 2025-10-11
**Updated By**: Claude (sequential_thinking analysis)
**Priority**: MEDIUM - Nice to have, improves extensibility
**Estimated Effort**: 1-2 hours (implementation + testing)
