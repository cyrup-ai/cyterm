# COMP_2: Remove command_input.rs Module

## OBJECTIVE

Delete `src/ui/command_input.rs` and move its utility functions into the `CommandPrompt` component as private methods. This refactoring improves encapsulation since these functions are only used by CommandPrompt.

**Target:** `src/ui/command_input.rs` does not exist; functionality preserved as private methods in `CommandPrompt`.

---

## CORE PROBLEM ANALYSIS

### Why This Task Exists

The `command_input.rs` module contains two public utility functions that are **only** used by `CommandPrompt`. Keeping them in a separate module violates encapsulation principles:

1. **Single Consumer:** Only `CommandPrompt` uses these functions (verified by codebase search)
2. **Tight Coupling:** Functions require `self.prompt` from CommandPrompt, creating awkward parameter passing
3. **Poor Cohesion:** UI rendering logic split unnecessarily across two files
4. **API Confusion:** Public functions that should be implementation details

### Current Architecture Pain Points

```
src/ui/command_input.rs (116 lines) → DELETE THIS
├── create_styled_input_lines()      [PUBLIC, should be PRIVATE]
└── create_command_block()           [PUBLIC, should be PRIVATE]

src/components/command_prompt.rs (167 lines) → AUGMENT THIS
└── draw() method
    ├── calls create_styled_input_lines(&visible_input_lines, &self.prompt)
    └── calls create_command_block(&[], input_str)
```

**Problem:** Functions are public but only have one call site. The `prompt` parameter is redundant since it's always `&self.prompt`.

---

## CODEBASE RESEARCH FINDINGS

### Verified Usage Analysis

**Search Results:**
```bash
# Only ONE import site (excluding module declaration)
$ grep -r "command_input" src/ --include="*.rs"
src/ui/mod.rs:pub mod command_input;                                              # Module declaration
src/components/command_prompt.rs:11:use command_input::{...};                    # Only consumer
```

**Function Call Sites:**
```bash
$ grep -n "create_styled_input_lines\|create_command_block" src/components/command_prompt.rs
11:        command_input::{create_command_block, create_styled_input_lines},    # Import
143:        let styled_lines = create_styled_input_lines(&visible_input_lines, &self.prompt);
146:        let block = create_command_block(&[], input_str);
```

**Conclusion:** Zero other consumers. Safe to inline into CommandPrompt.

### Dependency Graph (All Available)

The functions rely on these modules, all already imported by CommandPrompt:

```
CommandPrompt (existing imports)
├── ratatui::{prelude::*, widgets::*}        ✅ Already imported
├── crate::ui::DraculaTheme                   ✅ Already imported
├── crate::ui::util::calculate_cursor_position ✅ Already imported
│
New dependencies needed for methods:
├── crate::highlighting::highlight_shell_command()  ⚠️ Need to add
└── crate::ui::util::rounded_border_set()           ⚠️ Need to add
```

**Action Required:** Add to CommandPrompt imports:
- `crate::highlighting` (for `highlight_shell_command()`)
- `crate::ui::util::rounded_border_set` (for border rendering)

---

## IMPLEMENTATION PLAN

### STEP 1: Add Private Methods to CommandPrompt

**File:** [`src/components/command_prompt.rs`](../src/components/command_prompt.rs)

**Location:** After line 54 (after `get_cursor_editor_mut()`), before line 57 (before `impl Component`)

**Method 1: `create_styled_input_lines` (Private)**

This method processes multiline input with syntax highlighting. Key changes from original:
- Takes `&self` to access `self.prompt` directly (cleaner API)
- Parameter removed: `prompt: &'a str` (now accessed via `self.prompt`)
- Visibility: `fn` not `pub fn` (private to component)

```rust
/// Create styled input lines with syntax highlighting
///
/// Processes multi-line input, applying the prompt to the first line and
/// indentation to subsequent lines. Uses shell command syntax highlighting.
fn create_styled_input_lines<'a>(&self, input_str: &'a str) -> Vec<Line<'a>> {
    let input_lines: Vec<&str> = input_str.split('\n').collect();
    let mut styled_lines = Vec::new();

    // First line gets the prompt
    if let Some(first_line) = input_lines.first() {
        let prompt_span = Span::styled(
            &self.prompt,
            Style::default()
                .fg(DraculaTheme::CYAN)
                .add_modifier(Modifier::BOLD),
        );

        let highlighted_command = crate::highlighting::highlight_shell_command(first_line);
        let mut spans = vec![prompt_span];
        for (style, text) in highlighted_command {
            spans.push(Span::styled(text, style));
        }

        styled_lines.push(Line::from(spans));
    } else {
        styled_lines.push(Line::from(vec![Span::styled(
            &self.prompt,
            Style::default()
                .fg(DraculaTheme::CYAN)
                .add_modifier(Modifier::BOLD),
        )]));
    }

    // Subsequent lines get indentation matching the prompt width
    let indent = " ".repeat(self.prompt.chars().count());
    for line in input_lines.iter().skip(1) {
        let indent_span = Span::styled(
            indent.clone(),
            Style::default().fg(DraculaTheme::COMMENT),
        );

        let highlighted_line = crate::highlighting::highlight_shell_command(line);
        let mut spans = vec![indent_span];
        for (style, text) in highlighted_line {
            spans.push(Span::styled(text, style));
        }

        styled_lines.push(Line::from(spans));
    }

    styled_lines
}
```

**Method 2: `create_command_block` (Private)**

Creates the visual block container with optional completion hints. Key changes:
- Takes `&self` for consistency (even though not currently needed)
- Parameter removed: `_input_value: &str` (was unused with underscore prefix)
- Visibility: `fn` not `pub fn` (private to component)

```rust
/// Create command input block with completion hints
///
/// Returns a styled block with rounded borders. If completions are provided,
/// displays them in the title as a hint to the user.
fn create_command_block(&self, completions: &[String]) -> Block<'static> {
    use crate::ui::util::rounded_border_set;

    let border_color = Color::Rgb(28, 28, 28);
    let input_bg = DraculaTheme::BACKGROUND;
    let border_set = rounded_border_set();

    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_set(border_set)
        .border_style(
            Style::default()
                .fg(border_color)
                .add_modifier(Modifier::DIM),
        )
        .style(Style::default().bg(input_bg));

    if !completions.is_empty() {
        let mut hint_spans = vec![Span::styled(
            "Tab to complete: ",
            Style::default()
                .fg(DraculaTheme::COMMENT)
                .add_modifier(Modifier::DIM),
        )];

        hint_spans.push(Span::styled(
            completions[0].clone(),
            Style::default()
                .fg(DraculaTheme::PURPLE)
                .add_modifier(Modifier::ITALIC),
        ));

        if completions.len() > 1 {
            hint_spans.push(Span::styled(
                format!(" (+{} more)", completions.len() - 1),
                Style::default()
                    .fg(DraculaTheme::COMMENT)
                    .add_modifier(Modifier::DIM),
            ));
        }

        block = block
            .title(Line::from(hint_spans))
            .title_alignment(Alignment::Left);
    }

    block
}
```

---

### STEP 2: Update Import Section

**File:** [`src/components/command_prompt.rs`](../src/components/command_prompt.rs)

**Location:** Lines 6-15 (top of file)

**BEFORE:**
```rust
use crate::{
    action::Action,
    app::cursor::CursorEditor,
    config::Config,
    ui::{
        command_input::{create_command_block, create_styled_input_lines},
        theme::DraculaTheme,
        util::calculate_cursor_position,
    },
};
```

**AFTER:**
```rust
use crate::{
    action::Action,
    app::cursor::CursorEditor,
    config::Config,
    ui::{
        theme::DraculaTheme,
        util::calculate_cursor_position,
    },
};
```

**Changes:**
- ❌ Remove: `command_input::{create_command_block, create_styled_input_lines},`
- ✅ Keep: `DraculaTheme` and `calculate_cursor_position` (still needed)

**Note:** No need to explicitly import `highlighting` or `util::rounded_border_set` at the top level since they're used with full paths in the methods (`crate::highlighting::highlight_shell_command()` and `use crate::ui::util::rounded_border_set` scoped inside the method).

---

### STEP 3: Update Method Call Sites in `draw()`

**File:** [`src/components/command_prompt.rs`](../src/components/command_prompt.rs)

**Location:** Lines 143 and 146 in the `draw()` method

**BEFORE:**
```rust
let styled_lines = create_styled_input_lines(&visible_input_lines, &self.prompt);

// Use empty completions for now (will be populated by App later if needed)
let block = create_command_block(&[], input_str);
```

**AFTER:**
```rust
let styled_lines = self.create_styled_input_lines(&visible_input_lines);

// Use empty completions for now (will be populated by App later if needed)
let block = self.create_command_block(&[]);
```

**Changes:**
1. `create_styled_input_lines()` → `self.create_styled_input_lines()`
2. Remove `&self.prompt` argument (method accesses via `self`)
3. `create_command_block()` → `self.create_command_block()`
4. Remove `input_str` argument (was unused `_input_value`)

---

### STEP 4: Remove Module Declaration

**File:** [`src/ui/mod.rs`](../src/ui/mod.rs)

**Location:** Line 1

**BEFORE:**
```rust
pub mod command_input;
pub mod pseudo_terminal;
pub mod theme;
pub mod throbber;
pub mod util;
pub mod widgets;
```

**AFTER:**
```rust
pub mod pseudo_terminal;
pub mod theme;
pub mod throbber;
pub mod util;
pub mod widgets;
```

**Changes:**
- ❌ Delete: `pub mod command_input;`

---

### STEP 5: Delete Source File

**Action:** Remove the file from filesystem

```bash
rm /Volumes/samsung_t9/projects/cyterm/src/ui/command_input.rs
```

**Verification:**
```bash
test ! -f /Volumes/samsung_t9/projects/cyterm/src/ui/command_input.rs && echo "✅ Deleted" || echo "❌ Still exists"
```

---

### STEP 6: Compile and Verify

Run the standard linting and build workflow:

```bash
# Format code
cargo fmt

# Check compilation (must have zero warnings per CLAUDE.md conventions)
cargo check --message-format short --quiet

# Build release binary
cargo build --release

# Run application to smoke test
cargo run
```

**Expected Results:**
- ✅ Zero compilation errors
- ✅ Zero warnings (per CLAUDE.md: no warning suppression allowed)
- ✅ Application launches successfully
- ✅ Command prompt renders with syntax highlighting
- ✅ Multi-line input works correctly
- ✅ Cursor positioning unchanged

**Manual Verification in Running App:**
1. Type a command: `ls -la` (should see syntax highlighting)
2. Press Enter multiple times (test multi-line)
3. Type `git status` (verify command highlighting)
4. Move cursor with arrow keys (verify positioning)

---

## TECHNICAL DEEP DIVE

### Syntax Highlighting Integration

**How `create_styled_input_lines` Works:**

The method delegates to [`src/highlighting/mod.rs:60`](../src/highlighting/mod.rs#L60) for shell command highlighting:

```
Input: "git status --short"
  ↓
Split into lines (multi-line support)
  ↓
Line 1: Apply prompt "❯ " (cyan, bold) + highlight_shell_command()
  ↓
  highlight_shell_command() tokenizes:
    - "git" → CYAN (common command)
    - "status" → GREEN (subcommand)
    - "--short" → CYAN (option)
  ↓
Returns Vec<Line<'a>> with styled spans
```

**Shell Highlighting Rules (from highlighting module):**
- **Keywords:** `if`, `then`, `else`, `for`, `while` → Purple + Bold
- **Commands:** `cd`, `ls`, `grep`, `git`, `docker` → Cyan + Bold
- **Options:** `-flag`, `--option` → Cyan
- **Variables:** `$VAR`, `${VAR}` → Yellow
- **Strings:** `"text"`, `'text'` → Yellow

### Block Styling Details

**Visual Layout (from `create_command_block`):**

```
Without completions:
╭───────────────────────────────────╮
│ ❯ ls -la█                          │
╰───────────────────────────────────╯

With completions:
╭ Tab to complete: cargo (+3 more) ─╮
│ ❯ car█                             │
╰────────────────────────────────────╯
```

**Styling Details:**
- **Border:** Rounded corners via `rounded_border_set()` (╭╮╰╯)
- **Border Color:** `Rgb(28, 28, 28)` with DIM modifier (subtle)
- **Background:** `DraculaTheme::BACKGROUND` (`Rgb(39, 42, 54)`)
- **Completion Hints:**
  - Prefix text: Comment color + Dim
  - First completion: Purple + Italic
  - Count indicator: Comment color + Dim

### Signature Improvements

**Original (Public Functions):**
```rust
// In command_input.rs
pub fn create_styled_input_lines<'a>(input_str: &'a str, prompt: &'a str) -> Vec<Line<'a>>
pub fn create_command_block(completions: &[String], _input_value: &str) -> Block<'static>
```

**Refactored (Private Methods):**
```rust
// In CommandPrompt impl
fn create_styled_input_lines<'a>(&self, input_str: &'a str) -> Vec<Line<'a>>
fn create_command_block(&self, completions: &[String]) -> Block<'static>
```

**Benefits:**
1. ✅ **Fewer Parameters:** `prompt` accessed via `self.prompt` (no passing needed)
2. ✅ **Cleaner Signatures:** Removed unused `_input_value` parameter
3. ✅ **Proper Encapsulation:** `fn` not `pub fn` (private implementation details)
4. ✅ **Better Cohesion:** All CommandPrompt rendering logic in one file
5. ✅ **Clearer Intent:** Methods on struct vs. standalone functions

### Code Size Analysis

```
BEFORE:
  src/ui/command_input.rs          116 lines
  src/components/command_prompt.rs 167 lines
  TOTAL:                           283 lines

AFTER:
  src/ui/command_input.rs          0 lines (DELETED)
  src/components/command_prompt.rs ~287 lines (+120 for methods)
  TOTAL:                           287 lines

Net change: +4 lines (negligible, improved organization)
```

---

## DEFINITION OF DONE

### Success Criteria Checklist

- [ ] **File Deleted:** `src/ui/command_input.rs` does not exist
- [ ] **Methods Added:** `create_styled_input_lines()` is a private method in CommandPrompt
- [ ] **Methods Added:** `create_command_block()` is a private method in CommandPrompt
- [ ] **Imports Updated:** CommandPrompt does not import from `command_input` module
- [ ] **Calls Updated:** `draw()` calls `self.create_styled_input_lines(&visible_input_lines)` (line ~143)
- [ ] **Calls Updated:** `draw()` calls `self.create_command_block(&[])` (line ~146)
- [ ] **Module Declaration Removed:** `src/ui/mod.rs` does not contain `pub mod command_input;`
- [ ] **Compilation:** `cargo check --message-format short --quiet` returns zero warnings
- [ ] **Build:** `cargo build --release` completes successfully
- [ ] **Functionality:** Command prompt renders with syntax highlighting
- [ ] **Functionality:** Multi-line input displays correctly with indentation
- [ ] **Functionality:** Cursor positioning works as before

### Verification Commands

```bash
# 1. File must not exist
test ! -f src/ui/command_input.rs && echo "✅ File deleted" || echo "❌ File still exists"

# 2. No references to command_input module anywhere
[ $(grep -r "command_input" src/ --include="*.rs" | wc -l) -eq 0 ] && \
  echo "✅ No references" || echo "❌ References found"

# 3. Module not declared in ui/mod.rs
! grep -q "pub mod command_input" src/ui/mod.rs && \
  echo "✅ Module removed" || echo "❌ Module still declared"

# 4. Code compiles cleanly (zero warnings required per CLAUDE.md)
cargo fmt && cargo check --message-format short --quiet 2>&1 | \
  grep -q warning && echo "❌ Warnings found" || echo "✅ Clean compilation"

# 5. Full build succeeds
cargo build --release >/dev/null 2>&1 && \
  echo "✅ Build successful" || echo "❌ Build failed"

# 6. Application runs (quick smoke test)
timeout 2 cargo run 2>&1 | grep -q "Error" && \
  echo "❌ Runtime error" || echo "✅ App starts"
```

---

## SCOPE CONSTRAINTS

### ✅ MUST DO

- Move both functions into CommandPrompt as private methods
- Update call sites to use `self.method_name()`
- Remove imports and module declaration
- Delete `command_input.rs` file
- Ensure zero compilation warnings (CLAUDE.md requirement)
- Preserve exact existing functionality

### ❌ MUST NOT DO

- **NO unit tests** (not in scope for this task)
- **NO functional tests** (not in scope)
- **NO benchmarks** (not in scope)
- **NO documentation updates** (task file is sufficient)
- **NO feature additions** (pure refactoring only)
- **NO performance optimizations** (behavior must be identical)
- **NO UI changes** (visual output must be unchanged)

### Coding Standards (CLAUDE.md)

Per project conventions:
- All code must pass `cargo fmt`
- Zero compiler warnings (no `#[allow()]` suppression)
- Zero clippy warnings
- Rust official style (snake_case for functions/variables)
- Private methods for internal functionality

---

## COMPLEXITY ASSESSMENT

**Time Estimate:** 30-45 minutes

**Complexity Level:** Low
- Simple code movement (copy-paste into impl block)
- Update 2 call sites (add `self.`)
- Remove 1 import line
- Remove 1 module declaration
- Delete 1 file
- Verify compilation

**Risk Level:** Minimal
- Single component affected (CommandPrompt)
- No API surface changes (internal refactoring)
- Easy rollback (git revert if needed)
- Compilation errors will catch any mistakes
- Smoke test verifies functionality

**Testing Strategy:**
1. Compilation must succeed with zero warnings
2. Visual inspection: command prompt still renders correctly
3. Manual test: type commands, see syntax highlighting
4. Manual test: multi-line input with proper indentation
5. Manual test: cursor movement works correctly

---

## REFERENCES

### Source Files Modified

- [`src/components/command_prompt.rs`](../src/components/command_prompt.rs) - Add methods, update imports/calls
- [`src/ui/mod.rs`](../src/ui/mod.rs) - Remove module declaration

### Source Files Deleted

- [`src/ui/command_input.rs`](../src/ui/command_input.rs) - Delete entire file

### Dependencies Referenced

- [`src/highlighting/mod.rs`](../src/highlighting/mod.rs) - Line 60: `highlight_shell_command()`
- [`src/ui/theme.rs`](../src/ui/theme.rs) - DraculaTheme color constants
- [`src/ui/util.rs`](../src/ui/util.rs) - Line 4: `rounded_border_set()`, Line 18: `calculate_cursor_position()`

### Related Modules (No Changes)

- `src/app/completion.rs` - Uses `command_input` as parameter name (NOT the module)
- `src/app/mod.rs` - Has method `command_input()` (NOT related to this module)
- `src/main.rs` - Calls `app.command_input()` method (NOT the module)

---

**Task ID:** COMP_2
**Priority:** Medium (code quality improvement)
**Dependencies:** None
**Blocks:** None
**Estimated LOC Changed:** ~287 lines (120 added, 116 deleted, 4 modified)
