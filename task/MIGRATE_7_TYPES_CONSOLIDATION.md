# MIGRATE_7: Types Consolidation and Cleanup

## STATUS: Ready for Implementation
## DEPENDS ON: None (independent migration, can be done anytime)

---

## CORE OBJECTIVE

**Consolidate all scattered type definitions into a single `src/types.rs` module, eliminating duplication and providing a single source of truth for all domain types in the codebase.**

### Why This Matters

The current codebase has types scattered across multiple files:
- [`src/app/types.rs`](../src/app/types.rs) - 48 lines (Mode, HistoryEntry, re-exports JobInfo)
- [`src/app/history.rs`](../src/app/history.rs) - 125 lines (CommandHistory struct + file I/O methods)
- [`src/executor/job.rs`](../src/executor/job.rs) - 112 lines (JobInfo, JobStatus)
- Various inline type definitions

**Problems:**
1. **Finding types is hard** - Need to know which module owns which type
2. **Import paths are inconsistent** - Some types come from app, some from executor
3. **Re-exports create confusion** - `app/types.rs` re-exports `executor::JobInfo`
4. **Logic mixed with types** - `CommandHistory` has both struct definition AND file I/O
5. **Different conventions** - Some files have just types, others mix concerns

The [`src3/types.rs`](../src3/types.rs) architecture shows a better approach:
- ✅ All types in one place (147 lines)
- ✅ Clean separation: types here, logic elsewhere
- ✅ Consistent import path: `use crate::types::*`
- ✅ Easy to find and modify types
- ✅ No circular dependencies

**Benefits of consolidation:**
- One place to look for types
- Consistent import paths
- Easier refactoring
- Clear ownership
- Reduces cognitive load

---

## SOURCE CODE ANALYSIS

### Current State: Scattered Types

#### File 1: `src/app/types.rs` (48 lines)

```rust
use ratatui::style::Style;
use vt100::Screen;

// Re-export executor types
pub use crate::executor::JobInfo;  // ← CONFUSING: Re-export from another module

/// History entry for the REPL view
pub struct HistoryEntry {
    pub command: String,
    pub output: String,
    pub status: String,
    pub highlighted_output: Option<Vec<Vec<(Style, String)>>>,
    pub screen: Option<Screen>,
}

// Manual Clone implementation since Screen doesn't implement Clone
impl Clone for HistoryEntry { ... }

/// Component mode for UI styling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Normal,
    Insert,
    Home,
    Command,
    Jobs,
}

impl Default for Mode {
    fn default() -> Self {
        Self::Normal
    }
}
```

**Issues:**
- Re-exports `JobInfo` from executor (creates confusion)
- Only has 2 types + 1 re-export
- File is tiny but still exists separately

#### File 2: `src/app/history.rs` (125 lines)

```rust
/// Command history management for the App
pub struct CommandHistory {
    pub items: Vec<String>,
    pub index: Option<usize>,
    pub max_size: usize,
}

impl CommandHistory {
    pub fn new(max_size: usize) -> Self { ... }

    /// Get the history file path
    pub fn history_file_path() -> Result<PathBuf> { ... }

    /// Load command history from file
    pub fn load(&mut self) -> Result<()> { ... }

    /// Save command history to file
    pub fn save(&self) -> Result<()> { ... }

    /// Add a command to history
    pub fn add(&mut self, command: String) { ... }

    /// Move to previous command in history
    pub fn previous(&mut self, current_input: &mut String) { ... }

    /// Move to next command in history
    pub fn next(&mut self, current_input: &mut String) { ... }
}
```

**Issues:**
- **Mixes type definition with file I/O logic** - Bad separation of concerns
- Methods like `load()` and `save()` are persistence logic, not domain logic
- Should be: Type definition in `types.rs`, file I/O methods in `app/mod.rs`

**Current usage in `src/app/mod.rs:15`:**
```rust
use history::CommandHistory;
```

#### File 3: `src/executor/job.rs` (112 lines)

```rust
use serde::{Deserialize, Serialize};
use std::time::SystemTime;
use uuid::Uuid;
use vt100::Screen;

/// Status of a running job
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn is_running(&self) -> bool { ... }
    pub fn is_complete(&self) -> bool { ... }
}

impl std::fmt::Display for JobStatus { ... }

/// Information about a single background job
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobInfo {
    pub id: String,
    pub command: String,
    pub start_time: SystemTime,
    pub end_time: Option<SystemTime>,
    pub status: JobStatus,
    pub output: String,
    pub label: String,
    #[serde(skip)]
    pub current_screen: Option<Screen>,
}

impl PartialEq for JobInfo { ... }
impl Eq for JobInfo {}

impl JobInfo {
    pub fn new(command: String) -> Self { ... }
    pub fn complete(&mut self, success: bool) { ... }
    pub fn cancel(&mut self) { ... }
}
```

**Issues:**
- Domain types mixed with executor module
- Creates import confusion: `use crate::executor::job::JobInfo`
- Re-exported in `src/executor/mod.rs:5`
- Then re-exported AGAIN in `src/app/types.rs:5`

**Current import patterns:**
- [`src/executor/job_runner.rs:1`](../src/executor/job_runner.rs#L1): `use crate::executor::job::JobInfo;`
- [`src/message.rs:1`](../src/message.rs#L1): `use crate::executor::JobInfo;`
- [`src/app/types.rs:5`](../src/app/types.rs#L5): `pub use crate::executor::JobInfo;`

**Three different import paths for the same type!**

#### File 4: Re-exports in `src/executor/mod.rs`

```rust
pub mod job;
pub mod job_runner;
pub mod terminal;

pub use job::{JobInfo, JobStatus};
pub use job_runner::{JobEvent, JobRunner};
pub use terminal::TermSize;
```

**Issue:** Re-exports types to make them easier to access, but still requires `executor::` prefix.

### Target State: Consolidated Types

**File:** `src/types.rs` (147 lines in src3/)

**From src3/types.rs:**

```rust
use color_eyre::Result;
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Home,
    Command,
    Jobs,
}

/// Information about a job in the job view
#[derive(Clone, Debug, PartialEq)]
pub struct JobInfo {
    pub id: String,
    pub label: String,
    pub command: String,
    pub status: String,
    pub output: String,
    pub start_time: Instant,
}

/// History entry for command outputs
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    pub command: String,
    pub output: String,
    pub status: String,
    pub highlighted_output: Option<Vec<Vec<(Style, String)>>>,
}

/// Command history with navigation functionality
#[derive(Clone, Debug)]
pub struct CommandHistory {
    pub items: Vec<String>,
    pub max_size: usize,
    pub position: Option<usize>,
    pub saved_input: Option<String>,
}

impl CommandHistory {
    pub fn new(max_size: usize) -> Self { ... }
    pub fn add(&mut self, command: String) { ... }
    pub fn previous(&mut self, current_input: &mut String) { ... }
    pub fn next(&mut self, current_input: &mut String) { ... }
    pub fn reset_position(&mut self) { ... }
}

/// Completions for the command prompt
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    pub items: Vec<String>,
    pub selected: usize,
}

impl Default for Completions { ... }
```

**Key Differences from Current src/:**

1. **`JobInfo` is simpler** - src3/ uses `String` for status, current uses `JobStatus` enum
2. **`CommandHistory` methods different** - src3/ has `position` and `saved_input`, current has `index`
3. **No file I/O in CommandHistory** - Clean separation, persistence is in App
4. **All in one file** - Easy to find, consistent imports

**Note:** We'll adapt current src/ types (keep JobStatus enum, keep method signatures), but consolidate location.

---

## CURRENT USAGE ANALYSIS

### Import Locations

**Mode enum:**
- [`src/config.rs:1`](../src/config.rs#L1): `use crate::app::types::Mode;`

**HistoryEntry:**
- [`src/app/commands.rs:1`](../src/app/commands.rs#L1): `use crate::app::types::HistoryEntry;`

**CommandHistory:**
- [`src/app/mod.rs:15`](../src/app/mod.rs#L15): `use history::CommandHistory;`

**JobInfo:**
- [`src/executor/job_runner.rs:1`](../src/executor/job_runner.rs#L1): `use crate::executor::job::JobInfo;`
- [`src/message.rs:1`](../src/message.rs#L1): `use crate::executor::JobInfo;`
- [`src/app/types.rs:5`](../src/app/types.rs#L5): `pub use crate::executor::JobInfo;` (re-export)

**Total files to update:** 5 files with imports

---

## DETAILED IMPLEMENTATION PLAN

### Phase 1: Create Consolidated Types Module

**File:** `src/types.rs` (NEW - doesn't exist yet)

**Action:** Create new file with all type definitions

```rust
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;
use vt100::Screen;

/// Component mode for UI styling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    /// Normal mode
    Normal,
    /// Insert mode
    Insert,
    /// Home view mode
    Home,
    /// Command entry mode
    Command,
    /// Jobs view mode
    Jobs,
}

impl Default for Mode {
    fn default() -> Self {
        Self::Normal
    }
}

/// Status of a running job
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobStatus {
    /// Job is currently running
    Running,
    /// Job completed successfully
    Completed,
    /// Job failed with an error
    Failed,
    /// Job was cancelled by the user
    Cancelled,
}

impl JobStatus {
    /// Whether the job is still running
    pub fn is_running(&self) -> bool {
        matches!(self, JobStatus::Running)
    }

    /// Whether the job has completed (successfully or not)
    pub fn is_complete(&self) -> bool {
        !self.is_running()
    }

    /// Get string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            JobStatus::Running => "Running",
            JobStatus::Completed => "Completed",
            JobStatus::Failed => "Failed",
            JobStatus::Cancelled => "Cancelled",
        }
    }
}

impl std::fmt::Display for JobStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Information about a single background job
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobInfo {
    /// Unique identifier for the job
    pub id: String,
    /// The command that was executed
    pub command: String,
    /// When the job was started
    pub start_time: SystemTime,
    /// When the job completed, if it has
    pub end_time: Option<SystemTime>,
    /// Current status of the job
    pub status: JobStatus,
    /// Output text from the job
    pub output: String,
    /// A display label for the job
    pub label: String,
    /// Current terminal screen state (not serialized)
    #[serde(skip)]
    pub current_screen: Option<Screen>,
}

// Manual PartialEq implementation to handle Screen which doesn't implement PartialEq
impl PartialEq for JobInfo {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.command == other.command
            && self.start_time == other.start_time
            && self.end_time == other.end_time
            && self.status == other.status
            && self.output == other.output
            && self.label == other.label
        // Ignore current_screen for comparison
    }
}

// Manually implement Eq since vt100::Screen doesn't implement Eq
impl Eq for JobInfo {}

impl JobInfo {
    /// Create a new job info for a command
    pub fn new(command: String) -> Self {
        use uuid::Uuid;
        Self {
            id: Uuid::new_v4().to_string(),
            command: command.clone(),
            start_time: SystemTime::now(),
            end_time: None,
            status: JobStatus::Running,
            current_screen: None,
            output: String::new(),
            label: command,
        }
    }

    /// Mark the job as completed
    pub fn complete(&mut self, success: bool) {
        self.status = if success {
            JobStatus::Completed
        } else {
            JobStatus::Failed
        };
        self.end_time = Some(SystemTime::now());
        self.current_screen = None;
    }

    /// Mark the job as cancelled
    pub fn cancel(&mut self) {
        self.status = JobStatus::Cancelled;
        self.end_time = Some(SystemTime::now());
        self.current_screen = None;
    }
}

/// History entry for the REPL view
pub struct HistoryEntry {
    pub command: String,
    pub output: String,
    pub status: String,
    pub highlighted_output: Option<Vec<Vec<(Style, String)>>>,
    pub screen: Option<Screen>,
}

// Manual Clone implementation since Screen doesn't implement Clone
impl Clone for HistoryEntry {
    fn clone(&self) -> Self {
        Self {
            command: self.command.clone(),
            output: self.output.clone(),
            status: self.status.clone(),
            highlighted_output: self.highlighted_output.clone(),
            screen: None, // Screen doesn't implement Clone, so we set to None
        }
    }
}

/// Command history management for the App
#[derive(Debug, Clone)]
pub struct CommandHistory {
    pub items: Vec<String>,
    pub index: Option<usize>,
    pub max_size: usize,
}

impl CommandHistory {
    pub fn new(max_size: usize) -> Self {
        Self {
            items: Vec::with_capacity(max_size),
            index: None,
            max_size,
        }
    }

    /// Add a command to history
    pub fn add(&mut self, command: String) {
        // Check if the command is already in history (to avoid duplicates)
        if self.items.is_empty() || self.items.last().unwrap() != &command {
            // If we're at capacity, remove the oldest entry
            if self.items.len() >= self.max_size {
                self.items.remove(0);
            }
            // Add the new command to history
            self.items.push(command);
        }
        // Reset history index when adding a new command
        self.index = None;
    }

    /// Move to previous command in history
    pub fn previous(&mut self, current_input: &mut String) {
        if self.items.is_empty() {
            return;
        }

        if let Some(i) = self.index {
            if i > 0 {
                self.index = Some(i - 1);
            }
        } else {
            self.index = Some(self.items.len() - 1);
        }

        if let Some(i) = self.index {
            *current_input = self.items[i].clone();
        }
    }

    /// Move to next command in history
    pub fn next(&mut self, current_input: &mut String) {
        if self.items.is_empty() {
            return;
        }

        if let Some(i) = self.index {
            if i < self.items.len() - 1 {
                self.index = Some(i + 1);
                *current_input = self.items[i + 1].clone();
            } else {
                self.index = None;
                current_input.clear();
            }
        }
    }
}

/// Tab completion results
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Completions {
    pub items: Vec<String>,
    pub selected: usize,
}

impl Completions {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn current(&self) -> Option<&String> {
        self.items.get(self.selected)
    }

    pub fn next(&mut self) {
        if !self.items.is_empty() {
            self.selected = (self.selected + 1) % self.items.len();
        }
    }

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

**Add to `src/main.rs` (after line 1):**
```rust
mod types;
```

### Phase 2: Move History File I/O to App

**File:** `src/app/mod.rs`

**Current state (lines 97-102):**
```rust
/// Load command history from file
pub fn load_history(&mut self) -> color_eyre::Result<()> {
    self.command_history.load()
}

/// Save command history to file
pub fn save_history(&self) -> color_eyre::Result<()> {
    self.command_history.save()
}
```

**This calls methods on CommandHistory. After consolidation, we need to move the I/O logic here.**

**Replace with:**
```rust
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
};

/// Get the history file path
fn history_file_path() -> color_eyre::Result<PathBuf> {
    let mut path = dirs_next::home_dir()
        .ok_or_else(|| color_eyre::eyre::eyre!("Could not locate home directory"))?;
    path.push(".cyrun_history");
    Ok(path)
}

/// Load command history from file
pub fn load_history(&mut self) -> color_eyre::Result<()> {
    let path = history_file_path()?;

    // If the file doesn't exist, that's ok
    if !path.exists() {
        return Ok(());
    }

    let mut file = fs::File::open(path)?;
    let mut contents = String::new();
    file.read_to_string(&mut contents)?;

    // Parse the file - each line is a command
    self.command_history.items = contents
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.to_string())
        .take(self.command_history.max_size)
        .collect();

    Ok(())
}

/// Save command history to file
pub fn save_history(&self) -> color_eyre::Result<()> {
    let path = history_file_path()?;
    let mut file = fs::File::create(path)?;

    // Join commands with newlines and write to file
    let history_str = self.command_history.items.join("\n");
    file.write_all(history_str.as_bytes())?;

    Ok(())
}
```

**Key change:** File I/O logic moved from `CommandHistory` methods to `App` methods. `CommandHistory` is now a pure data structure.

### Phase 3: Update All Imports

**File 1: `src/config.rs:1`**

**OLD:**
```rust
use crate::app::types::Mode;
```

**NEW:**
```rust
use crate::types::Mode;
```

**File 2: `src/app/commands.rs:1`**

**OLD:**
```rust
use crate::app::types::HistoryEntry;
```

**NEW:**
```rust
use crate::types::HistoryEntry;
```

**File 3: `src/app/mod.rs:15`**

**OLD:**
```rust
use history::CommandHistory;
```

**NEW:**
```rust
use crate::types::CommandHistory;
```

**Also update any other imports in app/mod.rs:**
```rust
use crate::types::{CommandHistory, HistoryEntry, Mode};
```

**File 4: `src/executor/job_runner.rs:1`**

**OLD:**
```rust
use crate::executor::job::JobInfo;
```

**NEW:**
```rust
use crate::types::{JobInfo, JobStatus};
```

**File 5: `src/message.rs:1`**

**OLD:**
```rust
use crate::executor::JobInfo;
```

**NEW:**
```rust
use crate::types::JobInfo;
```

**File 6: `src/executor/mod.rs`**

**OLD:**
```rust
pub mod job;
pub mod job_runner;
pub mod terminal;

pub use job::{JobInfo, JobStatus};
pub use job_runner::{JobEvent, JobRunner};
pub use terminal::TermSize;
```

**NEW:**
```rust
pub mod job_runner;
pub mod terminal;

// Re-export commonly used types from types module for convenience
pub use crate::types::{JobInfo, JobStatus};
pub use job_runner::{JobEvent, JobRunner};
pub use terminal::TermSize;
```

**Note:** We delete `pub mod job;` since job.rs will be deleted.

### Phase 4: Delete Old Files

**DELETE these files:**
1. `src/app/types.rs` - All types moved to `src/types.rs`
2. `src/app/history.rs` - CommandHistory moved to `src/types.rs`, I/O moved to `src/app/mod.rs`
3. `src/executor/job.rs` - JobInfo and JobStatus moved to `src/types.rs`

**Update `src/app/mod.rs` module declarations:**

**OLD:**
```rust
pub mod commands;
pub mod completion;
pub mod cursor;
pub mod history;  // ← DELETE THIS
pub mod types;    // ← DELETE THIS

use types::{HistoryEntry, JobInfo};
use history::CommandHistory;
```

**NEW:**
```rust
pub mod commands;
pub mod completion;
pub mod cursor;

use crate::types::{CommandHistory, HistoryEntry, JobInfo, Mode};
```

### Phase 5: Verification

**Check no duplicates:**
```bash
# Should return 0 results (except src/types.rs)
grep -rn "pub enum Mode" src/ | grep -v "src/types.rs"
grep -rn "pub struct CommandHistory" src/ | grep -v "src/types.rs"
grep -rn "pub struct JobInfo" src/ | grep -v "src/types.rs"
grep -rn "pub enum JobStatus" src/ | grep -v "src/types.rs"
```

**Check all imports updated:**
```bash
# Should return 0 results
grep -rn "use crate::app::types" src/
grep -rn "use crate::app::history" src/
grep -rn "use crate::executor::job" src/ | grep -v "job_runner"
```

**Check new imports work:**
```bash
# Should return multiple results
grep -rn "use crate::types::" src/
```

**Compile check:**
```bash
cargo check --message-format short --quiet
```

---

## IMPLEMENTATION SEQUENCE

### Step 1: Create Types Module (15 min)

```bash
# Create new file
touch src/types.rs

# Copy content from Phase 1 implementation plan above
# (Full content provided in Phase 1)

# Add mod declaration to main.rs (after line 1)
# Edit src/main.rs, add: mod types;

# Verify compilation
cargo check --message-format short --quiet
```

### Step 2: Move History I/O to App (10 min)

```bash
# Edit src/app/mod.rs
# Add history_file_path(), load_history(), save_history() functions
# (See Phase 2 for full implementation)

# Verify compilation
cargo check --message-format short --quiet
```

### Step 3: Update All Imports (15 min)

Edit files in this order:
1. `src/config.rs` - Update Mode import
2. `src/app/commands.rs` - Update HistoryEntry import
3. `src/app/mod.rs` - Update CommandHistory import, remove mod declarations
4. `src/executor/job_runner.rs` - Update JobInfo import
5. `src/message.rs` - Update JobInfo import
6. `src/executor/mod.rs` - Update re-exports, remove `pub mod job;`

```bash
# Verify compilation after each file
cargo check --message-format short --quiet
```

### Step 4: Delete Old Files (5 min)

```bash
# Only delete AFTER Step 3 is complete and compiles!
rm src/app/types.rs
rm src/app/history.rs
rm src/executor/job.rs

# Verify compilation
cargo check --message-format short --quiet
```

### Step 5: Final Verification (10 min)

```bash
# Build
cargo build

# Run
cargo run

# Verify features work:
# - Mode switching
# - Command history (up/down arrows)
# - Job tracking
# - History entries display
```

---

## KEY PATTERNS TO FOLLOW

### Pattern 1: Single Source of Truth

**Bad (current):**
```rust
// Types scattered:
src/app/types.rs - Mode, HistoryEntry
src/app/history.rs - CommandHistory
src/executor/job.rs - JobInfo, JobStatus
```

**Good (target):**
```rust
// All types in one place:
src/types.rs - Mode, HistoryEntry, CommandHistory, JobInfo, JobStatus
```

**Why:** Easy to find, modify, and understand all domain types.

### Pattern 2: Separate Data from Logic

**Bad (current):**
```rust
// CommandHistory struct WITH file I/O methods
impl CommandHistory {
    pub fn load(&mut self) -> Result<()> { ... }
    pub fn save(&self) -> Result<()> { ... }
}
```

**Good (target):**
```rust
// CommandHistory is just data
pub struct CommandHistory {
    pub items: Vec<String>,
    pub index: Option<usize>,
    pub max_size: usize,
}

// File I/O is in App
impl App {
    pub fn load_history(&mut self) -> Result<()> { ... }
    pub fn save_history(&self) -> Result<()> { ... }
}
```

**Why:** Clean separation of concerns. Types module has no dependencies on file I/O.

### Pattern 3: Consistent Import Paths

**Bad (current):**
```rust
use crate::app::types::Mode;
use crate::app::history::CommandHistory;
use crate::executor::job::JobInfo;
use crate::executor::JobStatus;  // re-exported
```

**Good (target):**
```rust
use crate::types::{Mode, CommandHistory, JobInfo, JobStatus};
```

**Why:** Consistent, predictable, easy to remember.

### Pattern 4: No Re-exports for Types

**Bad (current):**
```rust
// In src/executor/mod.rs
pub use job::{JobInfo, JobStatus};

// In src/app/types.rs
pub use crate::executor::JobInfo;
```

**Good (target):**
```rust
// In src/executor/mod.rs (optional convenience)
pub use crate::types::{JobInfo, JobStatus};

// No re-exports in app/types.rs (that file is deleted!)
```

**Why:** Types come from one place, convenience re-exports are optional.

---

## CRITICAL MIGRATION NOTES

### What Gets Moved Where

**FROM `src/app/types.rs` → TO `src/types.rs`:**
- `Mode` enum (lines 29-48)
- `HistoryEntry` struct (lines 8-27)

**FROM `src/app/history.rs` → TO `src/types.rs`:**
- `CommandHistory` struct definition (lines 9-13)
- `CommandHistory::new()` method (lines 16-22)
- `CommandHistory::add()` method (lines 69-88)
- `CommandHistory::previous()` method (lines 91-107)
- `CommandHistory::next()` method (lines 110-124)

**FROM `src/app/history.rs` → TO `src/app/mod.rs`:**
- `history_file_path()` function (lines 25-30)
- `load()` method logic (lines 33-54)
- `save()` method logic (lines 57-66)

**FROM `src/executor/job.rs` → TO `src/types.rs`:**
- `JobStatus` enum (lines 6-40)
- `JobInfo` struct (lines 43-112)

**DELETED:**
- `src/app/types.rs` - Entire file
- `src/app/history.rs` - Entire file
- `src/executor/job.rs` - Entire file

### Dependencies

**Check if present:**
```bash
grep "uuid\|dirs_next" Cargo.toml
```

**If missing, add:**
```bash
cargo add uuid --features v4
cargo add dirs-next
```

**Already present from other migrations:**
- ✅ `ratatui` (for Style)
- ✅ `serde` (for Serialize, Deserialize)
- ✅ `vt100` (for Screen)

### Common Pitfalls

1. **Deleting files before updating imports** → Compile errors
   - Solution: Follow step order strictly

2. **Forgetting to move I/O logic to App** → Lost functionality
   - Solution: Check Phase 2, move load/save to app/mod.rs

3. **Missing import updates** → Compile errors
   - Solution: Use grep to find all imports, update systematically

4. **Forgetting to remove mod declarations** → Compile errors
   - Solution: Update src/app/mod.rs to remove `pub mod types;` and `pub mod history;`

5. **Not updating executor/mod.rs** → Compile errors
   - Solution: Remove `pub mod job;`, update re-exports

---

## EXPECTED RESULTS

### Before Migration

**File Structure:**
```
src/
├── app/
│   ├── types.rs (48 lines) - Mode, HistoryEntry, re-export JobInfo
│   ├── history.rs (125 lines) - CommandHistory + file I/O
│   └── ...
├── executor/
│   ├── job.rs (112 lines) - JobInfo, JobStatus
│   └── ...
```

**Import Patterns:**
```rust
use crate::app::types::Mode;
use crate::app::types::HistoryEntry;
use crate::app::history::CommandHistory;
use crate::executor::job::JobInfo;
use crate::executor::JobStatus;  // or ::job::JobStatus
```

**Issues:**
- 3 files with types
- Inconsistent import paths
- Mixed concerns (I/O in CommandHistory)
- Re-exports create confusion

### After Migration

**File Structure:**
```
src/
├── types.rs (NEW - ~280 lines) - ALL domain types
├── app/
│   └── mod.rs (updated) - History I/O logic added
├── executor/
│   └── mod.rs (updated) - No more job.rs
```

**Import Patterns:**
```rust
use crate::types::{Mode, HistoryEntry, CommandHistory, JobInfo, JobStatus};
```

**Improvements:**
- ✅ 1 file with all types
- ✅ Consistent import path
- ✅ Clean separation: types vs logic
- ✅ No re-export confusion
- ✅ Easy to find and modify types

---

## DEFINITION OF DONE

### Code Metrics

```bash
# New types module exists
test -f src/types.rs

# Old files deleted
test ! -f src/app/types.rs
test ! -f src/app/history.rs
test ! -f src/executor/job.rs

# All types in types.rs
grep -q "pub enum Mode" src/types.rs
grep -q "pub struct CommandHistory" src/types.rs
grep -q "pub struct JobInfo" src/types.rs
grep -q "pub enum JobStatus" src/types.rs
grep -q "pub struct HistoryEntry" src/types.rs
grep -q "pub struct Completions" src/types.rs

# No old imports remain
old_imports=$(grep -r "use crate::app::types\|use crate::app::history\|use crate::executor::job::" src/ | wc -l)
test $old_imports -eq 0

# New imports present
new_imports=$(grep -r "use crate::types::" src/ | wc -l)
test $new_imports -gt 0
```

### Functional Tests

**Domain Types:**
- [ ] Mode enum works (switching between Home/Command/Jobs)
- [ ] CommandHistory works (add, previous, next)
- [ ] JobInfo works (create, complete, cancel)
- [ ] JobStatus works (is_running, is_complete, display)
- [ ] HistoryEntry works (storing command outputs)
- [ ] Completions works (tab completion cycling)

**File I/O:**
- [ ] History loads from `~/.cyrun_history` on startup
- [ ] History saves to `~/.cyrun_history` on exit
- [ ] History persists across sessions
- [ ] Empty history file is ok (doesn't error)

**No Regressions:**
- [ ] All existing features work
- [ ] No compile errors
- [ ] No runtime errors
- [ ] All components render correctly

### Architecture Validation

- [ ] Single `src/types.rs` file exists
- [ ] All domain types consolidated
- [ ] No type duplication
- [ ] Consistent import paths (`use crate::types::*`)
- [ ] Clean separation (types vs logic)
- [ ] No circular dependencies

---

## OPTIONAL ENHANCEMENTS (Future Work)

### Enhancement 1: Add More Type Safety

```rust
// Type-safe JobId instead of String
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JobId(String);

impl JobId {
    pub fn new() -> Self {
        use uuid::Uuid;
        Self(Uuid::new_v4().to_string())
    }
}

// Use in JobInfo
pub struct JobInfo {
    pub id: JobId,  // Instead of String
    // ...
}
```

### Enhancement 2: Add Builder Pattern

```rust
impl JobInfo {
    pub fn builder(command: String) -> JobInfoBuilder {
        JobInfoBuilder::new(command)
    }
}

pub struct JobInfoBuilder {
    command: String,
    label: Option<String>,
}

impl JobInfoBuilder {
    pub fn label(mut self, label: String) -> Self {
        self.label = Some(label);
        self
    }

    pub fn build(self) -> JobInfo {
        JobInfo {
            id: Uuid::new_v4().to_string(),
            command: self.command.clone(),
            label: self.label.unwrap_or(self.command),
            // ... rest with defaults
        }
    }
}
```

### Enhancement 3: Add Type Aliases

```rust
// Convenient type aliases
pub type CommandList = Vec<String>;
pub type CompletionList = Vec<String>;
pub type HistoryList = Vec<HistoryEntry>;
```

---

## ROLLBACK PLAN

If consolidation breaks:

```bash
# Restore all deleted files
git checkout HEAD -- src/app/types.rs src/app/history.rs src/executor/job.rs

# Restore old imports
git checkout HEAD -- src/config.rs src/app/commands.rs src/app/mod.rs
git checkout HEAD -- src/executor/job_runner.rs src/executor/mod.rs src/message.rs

# Delete types.rs
rm src/types.rs

# Restore main.rs (remove mod types;)
git checkout HEAD -- src/main.rs

# Rebuild
cargo clean
cargo build
```

**Before starting migration:**
```bash
# Create backup branch
git checkout -b backup-pre-migrate-7
git add -A
git commit -m "Backup before MIGRATE_7"
git checkout main
```

---

## REFERENCES

### Source Files (in this repo)

- [`src/app/types.rs`](../src/app/types.rs) - Mode, HistoryEntry (48 lines)
- [`src/app/history.rs`](../src/app/history.rs) - CommandHistory (125 lines)
- [`src/executor/job.rs`](../src/executor/job.rs) - JobInfo, JobStatus (112 lines)
- [`src3/types.rs`](../src3/types.rs) - Target consolidated structure (147 lines)

### Key Code Locations

**Type Definitions:**
- [`src/app/types.rs:29-48`](../src/app/types.rs#L29-L48) - Mode enum
- [`src/app/types.rs:8-27`](../src/app/types.rs#L8-L27) - HistoryEntry
- [`src/app/history.rs:9-125`](../src/app/history.rs#L9-L125) - CommandHistory
- [`src/executor/job.rs:6-112`](../src/executor/job.rs#L6-L112) - JobInfo, JobStatus

**Import Locations:**
- [`src/config.rs:1`](../src/config.rs#L1) - Mode import
- [`src/app/commands.rs:1`](../src/app/commands.rs#L1) - HistoryEntry import
- [`src/app/mod.rs:15`](../src/app/mod.rs#L15) - CommandHistory import
- [`src/executor/job_runner.rs:1`](../src/executor/job_runner.rs#L1) - JobInfo import
- [`src/message.rs:1`](../src/message.rs#L1) - JobInfo import

**Re-exports:**
- [`src/executor/mod.rs:5`](../src/executor/mod.rs#L5) - JobInfo, JobStatus re-export
- [`src/app/types.rs:5`](../src/app/types.rs#L5) - JobInfo re-export

### External Documentation

- [Rust Module System](https://doc.rust-lang.org/book/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html)
- [When to use separate modules](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html)
- [Separation of Concerns](https://en.wikipedia.org/wiki/Separation_of_concerns)

---

## QUESTIONS & CLARIFICATIONS

### Q: Why consolidate types into one file?

**A:** Benefits outweigh costs for this codebase:
- **Easy to find** - One place to look for all types
- **Consistent imports** - `use crate::types::*` everywhere
- **Reduce cognitive load** - Don't need to remember which module owns which type
- **Easier refactoring** - Change a type definition once, imports stay the same

Tradeoffs:
- Larger file (~280 lines) - Acceptable for types module
- All types together - Good for seeing relationships

### Q: What about history file I/O logic?

**A:** Moved to `App` for clean separation:
- **Types module** - Pure data structures, no I/O
- **App module** - Business logic, including persistence
- This follows "data vs logic" separation pattern

### Q: Do we lose any functionality?

**A:** No! All functionality preserved:
- Mode enum works identically
- CommandHistory methods work identically
- JobInfo/JobStatus work identically
- History load/save works (just moved to different location)
- All existing code continues to work

### Q: What about Completions type?

**A:** Already exists in task spec:
- Defined in Phase 1 implementation
- Used by completion system (MIGRATE_5)
- Consolidated into types.rs with other types

### Q: Why keep some re-exports in executor/mod.rs?

**A:** Optional convenience:
- `pub use crate::types::{JobInfo, JobStatus};` in executor/mod.rs
- Allows `use crate::executor::{JobInfo, JobRunner}` if desired
- But primary import path is `use crate::types::JobInfo`
- This is just a convenience re-export, not required

### Q: What if I want types in separate files later?

**A:** Easy to split:
1. Move types to separate files (e.g., `src/types/job.rs`)
2. Re-export in `src/types/mod.rs`
3. Imports stay the same: `use crate::types::JobInfo`

This consolidation doesn't prevent future organization.

---

**Task File Updated**: 2025-10-11
**Updated By**: Claude (sequential_thinking analysis)
**Priority**: MEDIUM - Cleanup that improves maintainability
**Estimated Effort**: 1-2 hours (mostly mechanical changes)
