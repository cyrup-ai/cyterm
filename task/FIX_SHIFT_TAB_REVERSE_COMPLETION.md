# FIX: Shift+Tab Reverse Completion

## STATUS: DISABLED FEATURE
## PRIORITY: HIGH

---

## RESEARCH SUMMARY

**VERIFIED**: The issue is confirmed through codebase analysis. The `Completions::prev()` method exists and is fully implemented but can NEVER be called because the Tab key handler incorrectly treats both Shift+Tab and Tab identically when in completion mode.

### Key Findings (Line Numbers Verified: 2025-01-11)

1. **Completions Type** in [`src/types.rs:253-281`](../src/types.rs#L253)
   - Both `next()` and `prev()` methods are fully implemented
   - `prev()` has compiler warning: unused method
   - Cycling behavior: `next()` wraps forward (0→1→2→0), `prev()` wraps backward (0→n-1→n-2→0)
   
2. **Completion Provider System** in [`src/app/completion.rs`](../src/app/completion.rs)
   - `BasicCompletionProvider` handles slash commands (/, :) and common shell commands
   - `FileSystemCompletionProvider` handles path completion with directory detection
   - `CompositeCompletionProvider` combines multiple providers with deduplication
   
3. **App State** in [`src/app/mod.rs:41-44`](../src/app/mod.rs#L41)
   ```rust
   // Completion system
   completion_provider: Box<dyn CompletionProvider>,
   current_completions: Completions,
   ```

4. **Dependencies** (Verified in Cargo.toml)
   - crossterm 0.29.0: Provides `KeyModifiers::SHIFT` detection
   - ratatui 0.30.0-alpha.5: TUI rendering framework
   - Project name: cyrun (Terminal multiplexer optimized for command running)

---

## THE PROBLEM

### Root Cause: Broken Boolean Logic in Tab Key Handler

**Location**: [`src/app/mod.rs:676-685`](../src/app/mod.rs#L676)

**Current Broken Implementation**:
```rust
// Tab handling
KeyCode::Tab => {
    if key.modifiers.contains(KeyModifiers::SHIFT)
        || self.command_input().starts_with('/')
        || self.command_input().starts_with(':')
    {
        Some(Action::CommandComplete)  // ❌ WRONG: Both Shift+Tab and Tab trigger this
    } else {
        Some(Action::ToggleTab)
    }
}
```

**Problem Analysis**:
- **Line 677**: `if key.modifiers.contains(KeyModifiers::SHIFT) || ...`
- The OR condition combines SHIFT check with completion mode check
- **Bug**: When SHIFT is pressed, it triggers `CommandComplete` regardless of completion mode
- **Bug**: When in completion mode (/ or :), both Tab and Shift+Tab execute the same action
- **Result**: No way to distinguish forward vs backward completion
- **Side Effect**: Shift+Tab in non-completion mode incorrectly triggers completion

**Truth Table (Current Broken Behavior)**:
| Input Context | Key Press | Expected Action | Actual Action | Bug? |
|--------------|-----------|----------------|---------------|------|
| `/` | Tab | CommandComplete (forward) | CommandComplete | ✓ |
| `/` | Shift+Tab | CommandCompleteReverse (backward) | CommandComplete | ❌ |
| `ls` | Tab | ToggleTab | ToggleTab | ✓ |
| `ls` | Shift+Tab | ToggleTab | CommandComplete | ❌ |

---

## SOLUTION IMPLEMENTATION

### Overview

The fix requires **3 surgical changes** across **2 files**:
1. Add `CommandCompleteReverse` action variant
2. Fix Tab key handler logic to properly detect Shift+Tab vs Tab
3. Add reverse completion handler that calls `.prev()`

**Total lines to change**: ~40 lines  
**Complexity**: Low (boolean logic fix + handler duplication)  
**Risk**: Very low (isolated change, no side effects on other features)

---

### CHANGE 1: Add New Action Variant

**File**: [`src/action.rs`](../src/action.rs)  
**Location**: Line 25 (after `CommandComplete`)

**Current Code** (lines 21-26):
```rust
// Command mode actions
ExecuteCommand,
HistoryPrev,
HistoryNext,
CommandComplete,

// Cursor movement
```

**Add This Line**:
```rust
// Command mode actions
ExecuteCommand,
HistoryPrev,
HistoryNext,
CommandComplete,
CommandCompleteReverse,  // NEW: Enables backward completion cycling

// Cursor movement
```

**Why**: The Action enum needs a new variant to distinguish backward completion from forward completion.

---

### CHANGE 2: Fix Tab Key Handler Logic

**File**: [`src/app/mod.rs`](../src/app/mod.rs)  
**Location**: Lines 676-685 in `handle_key_event()` method

**Replace This** (lines 676-685):
```rust
// Tab handling
KeyCode::Tab => {
    if key.modifiers.contains(KeyModifiers::SHIFT)
        || self.command_input().starts_with('/')
        || self.command_input().starts_with(':')
    {
        Some(Action::CommandComplete)
    } else {
        Some(Action::ToggleTab)
    }
}
```

**With This**:
```rust
// Tab handling
KeyCode::Tab => {
    let is_completing = self.command_input().starts_with('/')
        || self.command_input().starts_with(':');
    
    if is_completing && key.modifiers.contains(KeyModifiers::SHIFT) {
        Some(Action::CommandCompleteReverse)  // Shift+Tab cycles backward
    } else if is_completing {
        Some(Action::CommandComplete)  // Tab cycles forward
    } else {
        Some(Action::ToggleTab)  // Not in completion mode
    }
}
```

**Key Changes**:
1. **Extract completion check**: `is_completing` variable makes logic clear and testable
2. **Fix boolean logic**: Use AND (&&) instead of OR (||) to check both conditions together
3. **Add reverse path**: Separate case for Shift+Tab that triggers `CommandCompleteReverse`
4. **Preserve existing behavior**: Non-completion Tab still triggers `ToggleTab`

**Truth Table (Fixed Behavior)**:
| Input Context | Key Press | `is_completing` | `SHIFT` | Action |
|--------------|-----------|----------------|---------|--------|
| `/` | Tab | true | false | CommandComplete |
| `/` | Shift+Tab | true | true | CommandCompleteReverse |
| `ls` | Tab | false | false | ToggleTab |
| `ls` | Shift+Tab | false | true | ToggleTab |

---

### CHANGE 3: Add Reverse Completion Handler

**File**: [`src/app/mod.rs`](../src/app/mod.rs)  
**Location**: In `handle_action()` method, after line 428 (after `Action::CommandComplete` handler)

**Context**: The existing `CommandComplete` handler is at lines 401-428:
```rust
Action::CommandComplete => {
    if let Some(prompt) = self.get_component::<CommandPrompt>("command_prompt") {
        let input = prompt.get_input();

        // Generate completions if we don't have any yet, or if input changed
        if self.current_completions.is_empty() {
            self.current_completions =
                self.completion_provider.generate_completions(input);
        }

        // If still empty, nothing to complete
        if self.current_completions.is_empty() {
            None
        } else {
            // Get current completion and apply it
            if let Some(completion) = self.current_completions.current() {
                let new_input = completion.clone();
                // Move to next for next Tab press (cycling)
                self.current_completions.next();  // ← Calls next()
                Some(new_input)
            } else {
                None
            }
        }
    } else {
        None
    }
}
```

**Add This Handler** (immediately after line 428):
```rust
Action::CommandCompleteReverse => {
    if let Some(prompt) = self.get_component::<CommandPrompt>("command_prompt") {
        let input = prompt.get_input();

        // Generate completions if we don't have any yet
        if self.current_completions.is_empty() {
            self.current_completions =
                self.completion_provider.generate_completions(input);
        }

        // If still empty, nothing to complete
        if self.current_completions.is_empty() {
            None
        } else {
            // Get current completion and apply it
            if let Some(completion) = self.current_completions.current() {
                let new_input = completion.clone();
                // Move to PREVIOUS for next Shift+Tab press (backward cycling)
                self.current_completions.prev();  // ← Calls prev() instead of next()
                Some(new_input)
            } else {
                None
            }
        }
    } else {
        None
    }
}
```

**Pattern Notes**:
- **Identical structure** to `CommandComplete` handler
- **Only difference**: Calls `.prev()` instead of `.next()` (line 12 in the new handler)
- **Shares completion generation**: Same logic for generating completions on first use
- **Automatic reset**: Uses existing reset mechanism (lines 452-457) when input changes

**Handler Flow**:
1. Get current input from `CommandPrompt` component
2. Generate completions if `current_completions` is empty
3. Get the currently selected completion with `.current()`
4. Apply the completion text to input
5. Call `.prev()` to move cursor to previous completion for next Shift+Tab

---

## IMPLEMENTATION DETAILS

### Completions Type Implementation

**Source**: [`src/types.rs:253-281`](../src/types.rs#L253)

**Full Implementation**:
```rust
/// Tab completion results with cycling support
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completions {
    pub items: Vec<String>,
    pub selected: usize,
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
                self.items.len() - 1  // Wrap to last item
            } else {
                self.selected - 1
            };
        }
    }
}
```

**Cycling Behavior**:
- `next()`: Forward wrap → `0 → 1 → 2 → ... → n-1 → 0`
- `prev()`: Backward wrap → `0 → n-1 → n-2 → ... → 1 → 0`
- Both handle empty lists safely (no-op if `items.is_empty()`)

**Example Cycle** (items: `["/clear", "/help", "/jobs"]`):
```
Initial:      selected=0 → "/clear"
Tab:          selected=1 → "/help"
Tab:          selected=2 → "/jobs"
Tab:          selected=0 → "/clear"   (wraps forward)
Shift+Tab:    selected=2 → "/jobs"    (wraps backward)
Shift+Tab:    selected=1 → "/help"
```

### Completion Reset Logic

**Location**: [`src/app/mod.rs:452-457`](../src/app/mod.rs#L452)

**Implementation**:
```rust
// Reset completions when input changes
match action {
    Action::InsertChar(_) | Action::Backspace | Action::Delete => {
        self.reset_completions();  // Calls Completions::default()
    }
    _ => {}
}
```

**Reset Function** (lines 373-376):
```rust
/// Reset completions when input changes
pub fn reset_completions(&mut self) {
    self.current_completions = Completions::default();
}
```

**Behavior**:
- Resets completion state when user types, backspaces, or deletes
- Forces fresh completion generation on next Tab/Shift+Tab
- Works correctly for both forward and reverse completion
- No changes needed for this fix

### Completion Provider System

**Source**: [`src/app/completion.rs`](../src/app/completion.rs)

The completion system uses a trait-based provider pattern:

```rust
pub trait CompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions;
}
```

**Active Providers**:

1. **BasicCompletionProvider** - Command completion
   - Slash commands: `/clear`, `/help`, `/jobs`, `/logs`, `/quit`, `/repl`
   - Colon shortcuts: `:c`, `:h`, `:j`, `:l`, `:q`, `:r`
   - Common shell commands: `ls`, `cd`, `pwd`, `echo`, `cat`, `grep`, `find`, etc.
   - Rust keywords: `fn`, `let`, `struct`, `impl`, `match`, etc.

2. **FileSystemCompletionProvider** - Path completion
   - Completes file and directory names
   - Adds trailing `/` for directories
   - Searches relative to current working directory
   - Filters based on input prefix

3. **CompositeCompletionProvider** - Combines providers
   - Tries all providers in sequence
   - Deduplicates results
   - Sorts alphabetically

**No changes needed** to completion providers for this fix.

---

## FILES TO MODIFY

### Summary of Changes

| File | Lines | Change Description |
|------|-------|-------------------|
| `src/action.rs` | 25-26 | Add `CommandCompleteReverse,` variant |
| `src/app/mod.rs` | 676-685 | Fix Tab key handler logic (9 lines) |
| `src/app/mod.rs` | After 428 | Add reverse completion handler (~28 lines) |

**Total**: 2 files, ~38 new/modified lines

### Detailed Change Locations

#### 1. `src/action.rs`
- **Line 25**: Insert `CommandCompleteReverse,` after `CommandComplete,`
- **Impact**: Enables reverse completion action in the event system

#### 2. `src/app/mod.rs` 
- **Lines 676-685**: Replace Tab key handler logic
  - Current: Broken OR logic that can't distinguish Shift+Tab from Tab
  - New: Proper AND logic with separate paths for forward/reverse
  
- **After line 428**: Add `Action::CommandCompleteReverse` handler
  - Pattern: Mirror of `CommandComplete` with `.prev()` instead of `.next()`
  - Location: Immediately after the existing `CommandComplete` handler block

---

## DEFINITION OF DONE

### Implementation Checklist

- [ ] `Action::CommandCompleteReverse` added to `src/action.rs` line 25
- [ ] Tab key logic fixed in `src/app/mod.rs` lines 676-685
- [ ] Reverse completion handler added in `src/app/mod.rs` after line 428
- [ ] `Completions::prev()` method is now called (no compiler warnings)
- [ ] Code compiles with `cargo check --message-format short --quiet`

### Behavioral Requirements

- [ ] **Forward Completion**: Tab cycles forward through completions
- [ ] **Reverse Completion**: Shift+Tab cycles backward through completions
- [ ] **Forward Wrap**: Last item → first item on Tab
- [ ] **Backward Wrap**: First item → last item on Shift+Tab
- [ ] **Input Reset**: Typing resets completion state
- [ ] **Non-Completion Mode**: Tab without `/` or `:` triggers `ToggleTab`
- [ ] **Shift Detection**: Shift+Tab outside completion mode remains `ToggleTab`

### Quality Requirements

- [ ] No compiler warnings (`cargo check` clean)
- [ ] No unused code warnings on `Completions::prev()`
- [ ] Consistent with existing code style
- [ ] No changes to completion providers needed
- [ ] No changes to reset logic needed

---

## MANUAL VERIFICATION STEPS

After implementing the changes, verify with these manual tests:

### Test Case 1: Forward Completion
```
1. Run: cargo run
2. Type: /
3. Press Tab 7 times
4. Expected sequence: /clear → /help → /jobs → /logs → /quit → /repl → /clear (wraps)
```

### Test Case 2: Reverse Completion  
```
1. Type: /
2. Press Shift+Tab 7 times
3. Expected sequence: /repl → /quit → /logs → /jobs → /help → /clear → /repl (wraps)
```

### Test Case 3: Mixed Direction
```
1. Type: /
2. Press Tab 2 times (should show /help)
3. Press Shift+Tab 1 time (should go back to /clear)
4. Press Tab 1 time (should return to /help)
```

### Test Case 4: Completion Reset
```
1. Type: /h
2. Press Tab (completes to /help)
3. Type: e (now input is /helpe)
4. Press Tab
5. Expected: Generates new completions (not cycling old ones)
```

### Test Case 5: Non-Completion Mode
```
1. Type: ls
2. Press Tab
3. Expected: Triggers ToggleTab (NOT completion)
4. Press Shift+Tab
5. Expected: Still triggers ToggleTab
```

### Test Case 6: Colon Commands
```
1. Type: :
2. Press Tab (should cycle forward: :c → :h → :j → :l → :q → :r)
3. Press Shift+Tab (should cycle backward)
```

---

## DEPENDENCIES

**Runtime Dependencies** (from Cargo.toml):
- **crossterm 0.29.0**: Provides `KeyModifiers::SHIFT` for modifier key detection
  - API: `crossterm::event::KeyModifiers`
  - Docs: https://docs.rs/crossterm/0.29.0/crossterm/event/struct.KeyModifiers.html
  
- **ratatui 0.30.0-alpha.5**: TUI framework (no changes needed)
  - Used for: Terminal UI rendering
  - No direct changes required for this fix

**No new dependencies required** for this feature.

---

## TECHNICAL NOTES

### Why the Bug Exists

The original implementation likely intended:
```rust
// Wrong interpretation: "If SHIFT OR if completing, then complete"
if key.modifiers.contains(KeyModifiers::SHIFT) 
    || self.command_input().starts_with('/')
```

Should have been:
```rust
// Correct: "If completing, then check which direction"
if self.command_input().starts_with('/') {
    if key.modifiers.contains(KeyModifiers::SHIFT) {
        // backward
    } else {
        // forward
    }
}
```

### Why prev() Was Never Called

- `Completions::prev()` was added in anticipation of this feature
- The Tab key handler never distinguished Shift+Tab from Tab
- No action variant existed to trigger the reverse handler
- Result: Fully implemented method that's unreachable

### Design Pattern

This fix follows the existing pattern in the codebase:
- **Action-based architecture**: User input → Action → Handler
- **Component separation**: Key handling separate from completion logic
- **State management**: Completion state in App, providers pluggable
- **Similar patterns**: See `HistoryPrev`/`HistoryNext` (lines 23-24 in action.rs)

---

## ESTIMATED SCOPE

- **Lines Changed**: ~38 lines across 2 files
- **Complexity**: Low (boolean logic fix + handler duplication)
- **Risk**: Very low (isolated change, no side effects)
- **Time Estimate**: 10-15 minutes for implementation
- **Testing Time**: 5-10 minutes for manual verification

---

## REFERENCE CITATIONS

### Source Code Files
- [`src/types.rs:253-281`](../src/types.rs#L253) - Completions type with next/prev methods
- [`src/app/completion.rs`](../src/app/completion.rs) - Completion provider trait and implementations
- [`src/app/mod.rs:41-44`](../src/app/mod.rs#L41) - App state with completion fields
- [`src/app/mod.rs:373-376`](../src/app/mod.rs#L373) - reset_completions() function
- [`src/app/mod.rs:401-428`](../src/app/mod.rs#L401) - Forward completion handler (CommandComplete)
- [`src/app/mod.rs:452-457`](../src/app/mod.rs#L452) - Completion reset on input change
- [`src/app/mod.rs:676-685`](../src/app/mod.rs#L676) - Broken Tab key handler (THE BUG)
- [`src/action.rs:1-65`](../src/action.rs) - Action enum definition

### External Documentation
- **crossterm KeyModifiers**: https://docs.rs/crossterm/0.29.0/crossterm/event/struct.KeyModifiers.html
- **crossterm KeyCode**: https://docs.rs/crossterm/0.29.0/crossterm/event/enum.KeyCode.html
- **Cargo.toml**: Project dependencies and configuration

---

## IMPLEMENTATION STRATEGY

### Order of Changes (Recommended)

1. **First**: Add `CommandCompleteReverse` to `src/action.rs`
   - Ensures enum is complete before using it
   
2. **Second**: Add the handler in `src/app/mod.rs`
   - Implements the action before triggering it
   
3. **Third**: Fix the Tab key logic in `src/app/mod.rs`
   - Last change to avoid compilation errors

### Validation Commands

```bash
# Check syntax and types
cargo check --message-format short --quiet

# Full build
cargo build --release

# Run with logging (if needed)
cargo run
```

---

## COMPLETION CRITERIA

**This task is complete when:**

1. ✅ All 3 code changes are implemented exactly as specified
2. ✅ `cargo check` passes with no warnings
3. ✅ All 6 manual test cases pass
4. ✅ Forward and reverse completion both work correctly
5. ✅ No regression in non-completion Tab behavior

**NOT required for this task:**
- ❌ Unit tests
- ❌ Integration tests
- ❌ Performance benchmarks
- ❌ Documentation updates
- ❌ CHANGELOG entries
- ❌ Code refactoring beyond the specified changes
