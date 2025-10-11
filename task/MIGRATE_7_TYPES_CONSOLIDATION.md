# MIGRATE_7: Types Consolidation and Cleanup

## STATUS: Ready for Implementation
## DEPENDS ON: None (independent migration, can be done anytime)

---

## CORE OBJECTIVE

**Consolidate all scattered type definitions into a single `src/types.rs` module, eliminating duplication and providing a single source of truth for all domain types in the codebase.**

This is a pure refactoring task - no functionality changes, just reorganization for better code maintainability.

### Why This Matters

The current codebase has types scattered across multiple files:
- [`src/app/types.rs`](../src/app/types.rs) - 87 lines (Mode, HistoryEntry, Completions, re-exports JobInfo)
- [`src/app/history.rs`](../src/app/history.rs) - 126 lines (CommandHistory struct + file I/O methods)
- [`src/executor/job.rs`](../src/executor/job.rs) - 108 lines (JobInfo, JobStatus)

**Problems:**
1. **Finding types is hard** - Need to know which module owns which type
2. **Import paths are inconsistent** - Some types come from app, some from executor
3. **Re-exports create confusion** - `app/types.rs` re-exports `executor::JobInfo`
4. **Logic mixed with types** - `CommandHistory` has both struct definition AND file I/O
5. **Different conventions** - Some files have just types, others mix concerns

**Benefits of consolidation:**
- One place to look for types
- Consistent import paths: `use crate::types::*`
- Easier refactoring
- Clear ownership
- Reduces cognitive load
- Better separation of concerns (types vs. logic)

---

## TYPES TO CONSOLIDATE

### From `src/app/types.rs` (87 lines)
1. **Mode enum** - UI mode switching (Home, Command, Jobs)
2. **HistoryEntry struct** - REPL history display
3. **Completions struct** - Tab completion state (items, selected index)
4. **Re-export of JobInfo** - Currently points to `executor::JobInfo` (will be removed)

### From `src/app/history.rs` (126 lines)
1. **CommandHistory struct** - Command history data structure (items, index, max_size)
2. **CommandHistory methods** - Navigation methods (add, previous, next)
3. **File I/O methods** - `history_file_path()`, `load()`, `save()` (MOVE to app/mod.rs, NOT types.rs)

### From `src/executor/job.rs` (108 lines)
1. **JobStatus enum** - Job state (Running, Completed, Failed, Cancelled)
2. **JobInfo struct** - Background job information and state

---

## CURRENT IMPORT ANALYSIS

### Files Importing from `app::types`
1. **src/config.rs:12** - `use crate::app::types::Mode;`
2. **src/components/command_prompt.rs:7** - `use crate::app::{cursor::CursorEditor, types::Mode},`
3. **src/components/status_bar.rs:2** - `use crate::app::types::Mode;`
4. **src/components/unified_view.rs:8** - `use crate::app::types::HistoryEntry;`
5. **src/app/mod.rs:14** - `use types::{Completions, HistoryEntry, JobInfo, Mode};`

### Files Importing from `executor`
1. **src/executor/job_runner.rs:1** - `use crate::executor::job::{JobInfo, JobStatus};`
2. **src/message.rs:1** - `use crate::executor::JobInfo;`
3. **src/executor/mod.rs:5** - `pub use job::{JobInfo, JobStatus};` (re-export)

### Files Importing from `app::history`
1. **src/app/mod.rs:14** - `use history::CommandHistory;`

**Total files requiring import updates: 8 files**

---

## IMPLEMENTATION PLAN

### Step 1: Create Consolidated `src/types.rs`

Create new file with ALL type definitions. This file will contain only types and their inherent methods - NO file I/O, NO business logic.

```rust
use ratatui::style::Style;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;
use vt100::Screen;

//═══════════════════════════════════════════════════════════════════════════
// UI MODE
//═══════════════════════════════════════════════════════════════════════════

/// Component mode for UI styling and key bindings
#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    /// Home view mode
    #[default]
    Home,
    /// Command entry mode
    Command,
    /// Jobs view mode
    Jobs,
}

//═══════════════════════════════════════════════════════════════════════════
// JOB TYPES
//═══════════════════════════════════════════════════════════════════════════

/// Status of a running job
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
}

impl std::fmt::Display for JobStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobStatus::Running => write!(f, "Running"),
            JobStatus::Completed => write!(f, "Completed"),
            JobStatus::Failed => write!(f, "Failed"),
            JobStatus::Cancelled => write!(f, "Cancelled"),
        }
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

//═══════════════════════════════════════════════════════════════════════════
// HISTORY TYPES
//═══════════════════════════════════════════════════════════════════════════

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
        } else {
            // If the command is the same as the last one, move it to the end to make it the most recent
            let last_index = self.items.len() - 1;
            self.items.swap_remove(last_index);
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

//═══════════════════════════════════════════════════════════════════════════
// COMPLETION TYPES
//═══════════════════════════════════════════════════════════════════════════

/// Tab completion results with cycling support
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

    /// Move to the next completion (cycles back to start)
    pub fn next(&mut self) {
        if !self.items.is_empty() {
            self.selected = (self.selected + 1) % self.items.len();
        }
    }

    /// Move to the previous completion (cycles to end)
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

**Add to `src/main.rs` after line 1:**
```rust
mod types;
```

### Step 2: Move File I/O Logic from CommandHistory to App

The `CommandHistory` struct should be a pure data structure. File I/O logic must move to `src/app/mod.rs`.

**In `src/app/mod.rs`, replace lines 97-102:**

**OLD (lines 97-102):**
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

**NEW:**
```rust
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

**Add imports at top of `src/app/mod.rs` if not already present:**
```rust
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
};
```

### Step 3: Update All Import Statements

Update imports in the following files to use `crate::types` instead of `app::types`, `app::history`, or `executor::job`:

**File: `src/config.rs:12`**
```rust
// OLD:
use crate::app::types::Mode;

// NEW:
use crate::types::Mode;
```

**File: `src/components/command_prompt.rs:7`**
```rust
// OLD:
use crate::app::{cursor::CursorEditor, types::Mode},

// NEW:
use crate::{
    app::cursor::CursorEditor,
    types::Mode,
},
```

**File: `src/components/status_bar.rs:2`**
```rust
// OLD:
use crate::app::types::Mode;

// NEW:
use crate::types::Mode;
```

**File: `src/components/unified_view.rs:8`**
```rust
// OLD:
use crate::app::types::HistoryEntry;

// NEW:
use crate::types::HistoryEntry;
```

**File: `src/app/mod.rs:14`**
```rust
// OLD:
use types::{Completions, HistoryEntry, JobInfo, Mode};
use history::CommandHistory;

// NEW:
use crate::types::{CommandHistory, Completions, HistoryEntry, JobInfo, Mode};
```

**File: `src/executor/job_runner.rs:1`**
```rust
// OLD:
use crate::executor::job::{JobInfo, JobStatus};

// NEW:
use crate::types::{JobInfo, JobStatus};
```

**File: `src/message.rs:1`**
```rust
// OLD:
use crate::executor::JobInfo;

// NEW:
use crate::types::JobInfo;
```

**File: `src/executor/mod.rs`**
```rust
// OLD:
pub mod job;
pub mod job_runner;
pub mod terminal;

pub use job::{JobInfo, JobStatus};
pub use job_runner::{JobEvent, JobRunner};
pub use terminal::TermSize;

// NEW:
pub mod job_runner;
pub mod terminal;

// Re-export types from types module for convenience
pub use crate::types::{JobInfo, JobStatus};
pub use job_runner::{JobEvent, JobRunner};
pub use terminal::TermSize;
```

**File: `src/app/mod.rs` - Remove module declarations**
```rust
// OLD:
pub mod commands;
pub mod completion;
pub mod cursor;
pub mod history;  // ← REMOVE THIS LINE
pub mod types;    // ← REMOVE THIS LINE

// NEW:
pub mod commands;
pub mod completion;
pub mod cursor;
```

### Step 4: Delete Old Files

**ONLY delete these files AFTER all imports are updated and code compiles:**

```bash
rm src/app/types.rs
rm src/app/history.rs
rm src/executor/job.rs
```

### Step 5: Verify Compilation

```bash
cargo fmt && cargo check --message-format short --quiet
```

If successful, the migration is complete.

---

## VERIFICATION CHECKLIST

Run these commands to verify the migration was successful:

```bash
# 1. Verify no old type files remain
ls src/app/types.rs 2>/dev/null && echo "ERROR: app/types.rs still exists"
ls src/app/history.rs 2>/dev/null && echo "ERROR: app/history.rs still exists"  
ls src/executor/job.rs 2>/dev/null && echo "ERROR: executor/job.rs still exists"

# 2. Verify new types.rs exists
ls src/types.rs || echo "ERROR: src/types.rs doesn't exist"

# 3. Check for any remaining old imports
grep -rn "use crate::app::types" src/ && echo "ERROR: Found old app::types imports"
grep -rn "use crate::app::history" src/ && echo "ERROR: Found old app::history imports"
grep -rn "use crate::executor::job::" src/ | grep -v job_runner && echo "ERROR: Found old executor::job imports"

# 4. Verify new imports are in place
grep -rn "use crate::types::" src/ || echo "ERROR: No new crate::types imports found"

# 5. Build and run
cargo build && cargo run
```

---

## DEFINITION OF DONE

This migration is complete when:

1. ✅ **src/types.rs exists** and contains all type definitions (Mode, JobStatus, JobInfo, HistoryEntry, CommandHistory, Completions)
2. ✅ **Old files deleted** - src/app/types.rs, src/app/history.rs, src/executor/job.rs no longer exist
3. ✅ **All imports updated** - No imports from app::types, app::history, or executor::job remain (except in executor/mod.rs re-exports)
4. ✅ **File I/O moved** - CommandHistory load/save logic is now in src/app/mod.rs, not in the type itself
5. ✅ **Code compiles** - `cargo check` passes with no warnings
6. ✅ **Application runs** - `cargo run` executes successfully
7. ✅ **All features work** - Mode switching, command history (up/down arrows), job tracking, history display all function correctly

---

## KEY PATTERNS

### Pattern 1: Types in One Place
```rust
// ❌ BAD: Types scattered
src/app/types.rs
src/app/history.rs  
src/executor/job.rs

// ✅ GOOD: All types together
src/types.rs
```

### Pattern 2: Separate Data from Logic
```rust
// ❌ BAD: Type with I/O methods
impl CommandHistory {
    pub fn load(&mut self) -> Result<()> { /* file I/O */ }
}

// ✅ GOOD: Type is pure data, I/O is elsewhere
impl App {
    pub fn load_history(&mut self) -> Result<()> { /* file I/O */ }
}
```

### Pattern 3: Consistent Imports
```rust
// ❌ BAD: Inconsistent paths
use crate::app::types::Mode;
use crate::executor::job::JobInfo;

// ✅ GOOD: Single source
use crate::types::{Mode, JobInfo};
```

### Pattern 4: No Type Re-exports
```rust
// ❌ BAD: Re-exporting types
pub use crate::executor::JobInfo;  // in app/types.rs

// ✅ GOOD: Direct imports
use crate::types::JobInfo;  // everywhere
```

---

## NOTES

- This is a **pure refactoring** - no functionality changes
- All type signatures remain identical
- All method implementations stay the same (just moved)
- File I/O logic moves from CommandHistory methods to App methods
- The only behavioral change is WHERE code lives, not WHAT it does
- Compile early and often to catch import issues quickly
- Do NOT attempt to "improve" types during this migration - just move them

---

## ESTIMATED TIME

- **Step 1** (Create types.rs): 10 minutes
- **Step 2** (Move file I/O): 10 minutes  
- **Step 3** (Update imports): 20 minutes
- **Step 4** (Delete old files): 2 minutes
- **Step 5** (Verify): 5 minutes

**Total: ~45 minutes**
