# Production Quality Fixes for completion_manager.rs

## USER OBJECTIVE
Make completion_manager.rs production-grade by eliminating all identified code quality issues while maintaining full functionality.

## MILESTONE STATUS
- ✅ CM_UI_1: Structure (COMPLETE)
- ✅ CM_UI_2: Data Management (COMPLETE)
- ✅ CM_UI_3: Rendering (COMPLETE)
- ✅ CM_UI_4: Interaction (COMPLETE)
- ✅ CM_UI_5: Persistence (COMPLETE)
- 🔄 PRODUCTION_QUALITY: Code quality refinement (IN PROGRESS)

---

## ARCHITECTURE OVERVIEW

### Issue #2: Input Validation (CRITICAL - Data Corruption Risk)
**Problem:** Current validation only checks empty/spaces. Allows JSON-breaking chars (quotes, newlines, brackets).
**Impact:** User input like `test"cmd` produces invalid JSON5: `"test"cmd""`
**Solution:** Whitelist validation - allow only safe characters [a-zA-Z0-9_-.]
**Location:** src/components/completion_manager.rs:276-284 (add_item method)

### Issue #3: Code Duplication (HIGH - Maintenance Hazard)
**Problem:** INTERNAL_COMMANDS list defined twice (lines 135 & 401)
**Impact:** Changes must be synced manually, easy to forget, bugs
**Solution:** Single const at impl block start, referenced by both functions
**Location:** src/components/completion_manager.rs:76 (after impl CompletionManager {)

### Issue #4: Performance (HIGH - Frame Rate Impact)
**Problem:** get_current_items() called 3x per frame (draw_sidebar, draw_items_list, draw_preview)
**Impact:** Creates HashSets, temp providers, filters lists 3x = wasted allocations
**Solution:** Cache categorized items in struct, invalidate on mutations
**Location:** Multiple - struct definition, get_current_items(), add/remove/save methods

### Issue #5: Regex Robustness (MEDIUM - Edge Case Bug)
**Problem:** Pattern `[^\]]*` breaks if command names contain `]`
**Impact:** Commands like `"cmd[1]"` cause regex to match incorrectly
**Solution:** Improved regex that handles quoted strings: `(?:[^"\[\]]|"[^"]*")*`
**Location:** src/components/completion_manager.rs:491 & 504 (save_changes method)

### Issue #6: Format Preservation (MEDIUM - User Experience)
**Problem:** Hardcoded 6-space indentation overwrites user's formatting
**Impact:** User's 2-space or tab indentation gets destroyed
**Solution:** Detect existing indentation pattern, use it in replacements
**Location:** src/components/completion_manager.rs:499-508 (save_changes method)

---

## ISSUE #2: INPUT VALIDATION (CRITICAL)

<thinking>
- Current check: `name.is_empty() || name.contains(' ')`
- Missing: quotes, newlines, brackets, backslashes, control chars
- Whitelist approach: Only allow [a-zA-Z0-9_-.]
- Why whitelist? Safer - explicitly define what's allowed vs blacklisting what's forbidden
- Implementation: Small validation function, call before processing
- Error handling: Return descriptive error message via Dialog::Error
</thinking>

### TODO 2.1: Add input validation helper function
**File:** `src/components/completion_manager.rs`
**Line:** ~270 (before add_item method)

**Implementation:**
```rust
/// Validates command/keyword name for safe JSON5 serialization
/// 
/// Allowed: alphanumeric, underscore, hyphen, period
/// Disallowed: spaces, quotes, brackets, backslashes, control chars
///
/// Returns: Ok(()) if valid, Err(message) if invalid
fn validate_item_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Name cannot be empty".to_string());
    }
    
    if name.len() > 64 {
        return Err("Name too long (max 64 characters)".to_string());
    }
    
    for ch in name.chars() {
        if !ch.is_alphanumeric() && ch != '_' && ch != '-' && ch != '.' {
            return Err(format!(
                "Invalid character '{}': only letters, numbers, underscore, hyphen, and period allowed",
                ch
            ));
        }
    }
    
    Ok(())
}
```

**Architecture Notes:**
- Private function, not exposed outside module
- Returns Result for composability
- Descriptive errors guide user to fix input
- Length limit prevents DoS

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 2.2: Integrate validation into add_item()
**File:** `src/components/completion_manager.rs`
**Line:** 276-284 (replace existing validation)

**Implementation:**
Replace lines 276-280:
```rust
// OLD:
if name.is_empty() || name.contains(' ') {
    self.dialog = Some(Dialog::Error {
        message: "Invalid name: cannot be empty or contain spaces".to_string(),
    });
    return;
}
```

With:
```rust
// NEW:
if let Err(error_msg) = validate_item_name(&name) {
    self.dialog = Some(Dialog::Error {
        message: error_msg,
    });
    return;
}
```

**Architecture Notes:**
- Centralized validation - single point of change
- Error messages automatically correct
- Type-safe with Result pattern

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### QA 2: Verify input validation completeness
**File:** `src/components/completion_manager.rs`
**Test Scenarios:**

Act as an Objective QA Rust developer. Rate the input validation implementation against these acceptance criteria:

1. ✅ Empty string rejected
2. ✅ String with spaces rejected
3. ✅ String with quotes rejected (NEW)
4. ✅ String with brackets rejected (NEW)
5. ✅ String with newlines rejected (NEW)
6. ✅ String with backslashes rejected (NEW)
7. ✅ Valid alphanumeric + `_-. ` accepted
8. ✅ Error messages are descriptive
9. ✅ No unwrap/expect calls
10. ✅ Compiles without warnings

**Verification Method:**
```bash
# Check validation function exists
grep -n "fn validate_item_name" src/components/completion_manager.rs

# Verify integration
grep -n "validate_item_name(&name)" src/components/completion_manager.rs

# Compile check
cargo check --message-format short --quiet
```

**Expected Result:** All checks pass, validation prevents JSON-breaking characters

**DO NOT IGNORE REAL ISSUES. DO NOT FABRICATE ISSUES THAT DON'T EXIST.**

---

## ISSUE #3: CODE DUPLICATION (HIGH)

<thinking>
- Internal commands list appears at lines 135 & 401
- Same 12 commands: /jobs, /logs, /repl, /help, /clear, /quit, :j, :l, :r, :h, :c, :q
- Used in categorize_commands() and get_additional_commands()
- Solution: Create const at impl block start
- Type: const array reference for zero allocation
- Name: INTERNAL_COMMANDS (SCREAMING_SNAKE_CASE for const)
</thinking>

### TODO 3.1: Create INTERNAL_COMMANDS constant
**File:** `src/components/completion_manager.rs`
**Line:** 76 (immediately after `impl CompletionManager {`)

**Implementation:**
```rust
impl CompletionManager {
    /// Built-in cyterm commands that cannot be removed
    const INTERNAL_COMMANDS: &'static [&'static str] = &[
        "/jobs", "/logs", "/repl", "/help", "/clear", "/quit",
        ":j", ":l", ":r", ":h", ":c", ":q",
    ];
```

**Architecture Notes:**
- const not static - no runtime initialization
- &'static [&'static str] - zero allocation, just references
- Associated const - scoped to impl block
- Comment explains purpose

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 3.2: Update categorize_commands() to use constant
**File:** `src/components/completion_manager.rs`
**Line:** 135-142 (remove array, use constant)

**Implementation:**
Replace lines 135-142:
```rust
// OLD:
let internal: HashSet<String> = [
    "/jobs", "/logs", "/repl", "/help", "/clear", "/quit", ":j", ":l", ":r", ":h", ":c",
    ":q",
]
.iter()
.map(|s| s.to_string())
.collect();
```

With:
```rust
// NEW:
let internal: HashSet<String> = Self::INTERNAL_COMMANDS
    .iter()
    .map(|s| s.to_string())
    .collect();
```

**Architecture Notes:**
- Self::INTERNAL_COMMANDS references associated const
- Same functionality, single source of truth
- Pattern preserved for consistency

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 3.3: Update get_additional_commands() to use constant
**File:** `src/components/completion_manager.rs`
**Line:** 401-408 (remove duplicate array, use constant)

**Implementation:**
Replace lines 401-408:
```rust
// OLD:
let internal: HashSet<String> = [
    "/jobs", "/logs", "/repl", "/help", "/clear", "/quit", ":j", ":l", ":r", ":h", ":c",
    ":q",
]
.iter()
.map(|s| s.to_string())
.collect();
```

With:
```rust
// NEW:
let internal: HashSet<String> = Self::INTERNAL_COMMANDS
    .iter()
    .map(|s| s.to_string())
    .collect();
```

**Architecture Notes:**
- Identical change to categorize_commands()
- Both functions now reference same source
- Future changes only require updating constant

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### QA 3: Verify code duplication eliminated
**File:** `src/components/completion_manager.rs`

Act as an Objective QA Rust developer. Verify DRY compliance:

**Verification Method:**
```bash
# Should find ZERO occurrences of the inline array
grep -c '"/jobs", "/logs", "/repl"' src/components/completion_manager.rs
# Expected: 0

# Should find ONE const definition
grep -c 'const INTERNAL_COMMANDS' src/components/completion_manager.rs
# Expected: 1

# Should find TWO references to the const
grep -c 'Self::INTERNAL_COMMANDS' src/components/completion_manager.rs
# Expected: 2

# Compile check
cargo check --message-format short --quiet
```

**Expected Result:** Single source of truth, no duplication

**DO NOT IGNORE REAL ISSUES. DO NOT FABRICATE ISSUES THAT DON'T EXIST.**

---

## ISSUE #4: PERFORMANCE OPTIMIZATION (HIGH)

<thinking>
- get_current_items() called 3x per frame:
  - draw_sidebar() line 594
  - draw_items_list() line 667
  - draw_preview() line 729
- Each call creates HashSets, temp providers, filters
- Solution: Cache pattern
  - Add Option<Vec<CompletionItem>> to struct
  - Check cache first in get_current_items()
  - Invalidate cache on mutations: add_item, remove_selected, save_changes
- Cache lifetime: Until next mutation
- Thread safety: Not needed (Rc<RefCell<>> is single-threaded)
</thinking>

### TODO 4.1: Add cached_items field to struct
**File:** `src/components/completion_manager.rs`
**Line:** 45 (after removed_keywords field)

**Implementation:**
Add new field:
```rust
pub struct CompletionManager {
    // ... existing fields ...
    
    /// Runtime tracking: keywords removed this session
    removed_keywords: Vec<String>,
    
    /// Cached categorized items (invalidated on mutations)
    cached_items: Option<Vec<CompletionItem>>,
}
```

**Architecture Notes:**
- Option<T> for optional caching
- None = cache invalid, Some = cache valid
- Stored as Vec not reference - owned data

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 4.2: Initialize cached_items in new()
**File:** `src/components/completion_manager.rs`
**Line:** 78-98 (new method)

**Implementation:**
Add field to initialization:
```rust
Self {
    config: Config::default(),
    visible: false,
    active_tab: Tab::Commands,
    selected_index: 0,
    dialog: None,
    command_provider,
    original_additional_commands,
    original_additional_keywords,
    added_commands: Vec::new(),
    removed_commands: Vec::new(),
    added_keywords: Vec::new(),
    removed_keywords: Vec::new(),
    cached_items: None, // NEW
}
```

**Architecture Notes:**
- Initialize as None (cache invalid)
- First call to get_current_items() will populate

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 4.3: Update get_current_items() to use cache
**File:** `src/components/completion_manager.rs`
**Line:** 120-131 (get_current_items method)

**Implementation:**
Replace entire method:
```rust
fn get_current_items(&mut self) -> &[CompletionItem] {
    // Return cached items if valid
    if let Some(ref items) = self.cached_items {
        return items;
    }
    
    // Safe borrow with graceful fallback
    let provider = match self.command_provider.try_borrow() {
        Ok(p) => p,
        Err(_) => {
            // Cannot borrow - return empty slice
            self.cached_items = Some(Vec::new());
            return &[];
        }
    };
    
    // Calculate and cache items
    let items = match self.active_tab {
        Tab::Commands => self.categorize_commands(provider.list_commands()),
        Tab::Keywords => self.categorize_keywords(provider.list_keywords()),
    };
    
    self.cached_items = Some(items);
    self.cached_items.as_ref().unwrap().as_slice()
}
```

**Architecture Notes:**
- Changed signature: &mut self (needs mutation for cache)
- Changed return: &[CompletionItem] (slice reference, not owned Vec)
- Cache-first: Check cached_items before calculation
- Store result: Always cache after calculation
- Callers unchanged: Slice reference works same as Vec

**IMPORTANT:** This changes method signature from `&self` to `&mut self`. All call sites must be updated to pass mutable reference.

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 4.4: Invalidate cache in add_item()
**File:** `src/components/completion_manager.rs`
**Line:** 287-318 (add_item method, after successful add)

**Implementation:**
Add cache invalidation after each successful add:
```rust
match self.active_tab {
    Tab::Commands => {
        let mut provider = match self.command_provider.try_borrow_mut() {
            Ok(p) => p,
            Err(_) => { /* error handling */ }
        };
        provider.add_command(name.clone());
        self.added_commands.push(name);
        self.cached_items = None; // INVALIDATE CACHE
    }
    Tab::Keywords => {
        let mut provider = match self.command_provider.try_borrow_mut() {
            Ok(p) => p,
            Err(_) => { /* error handling */ }
        };
        provider.add_keyword(name.clone());
        self.added_keywords.push(name);
        self.cached_items = None; // INVALIDATE CACHE
    }
}
```

**Architecture Notes:**
- Invalidate immediately after mutation
- Next call to get_current_items() will recalculate
- Simple None assignment = cache invalid

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 4.5: Invalidate cache in remove_selected()
**File:** `src/components/completion_manager.rs`
**Line:** 356-375 (remove_selected method, after successful removal)

**Implementation:**
Add cache invalidation after successful removal:
```rust
CompletionItem::Command { name, source } => {
    if matches!(source, ItemSource::Internal) {
        // Error - cannot remove internal
        return;
    }
    
    let mut provider = match self.command_provider.try_borrow_mut() { /* ... */ };
    if provider.remove_command(name) {
        self.removed_commands.push(name.clone());
        self.cached_items = None; // INVALIDATE CACHE
    }
}
CompletionItem::Keyword { name, .. } => {
    let mut provider = match self.command_provider.try_borrow_mut() { /* ... */ };
    if provider.remove_keyword(name) {
        self.removed_keywords.push(name.clone());
        self.cached_items = None; // INVALIDATE CACHE
    }
}
```

**Architecture Notes:**
- Invalidate only if removal succeeded
- provider.remove_* returns bool indicating success

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 4.6: Invalidate cache in save_changes() success path
**File:** `src/components/completion_manager.rs`
**Line:** ~1000 (update method, Dialog::Save handling, after successful save)

**Implementation:**
Find the save success path (currently around line 977-985):
```rust
Action::InsertChar('y') | Action::InsertChar('Y') => {
    if let Err(e) = self.save_changes() {
        self.dialog = Some(Dialog::Error { message: e });
    } else {
        self.dialog = None;
        // Reset tracking
        self.added_commands.clear();
        self.removed_commands.clear();
        self.added_keywords.clear();
        self.removed_keywords.clear();
        self.cached_items = None; // INVALIDATE CACHE
    }
    return Ok(None);
}
```

**Architecture Notes:**
- Invalidate after successful save and tracking clear
- Config reload may have changed provider state
- Forces fresh calculation next frame

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 4.7: Invalidate cache in toggle() when opening
**File:** `src/components/completion_manager.rs`
**Line:** 100-108 (toggle method)

**Implementation:**
```rust
pub fn toggle(&mut self) {
    self.visible = !self.visible;
    if self.visible {
        // Reset state when opening
        self.selected_index = 0;
        self.dialog = None;
        self.cached_items = None; // INVALIDATE CACHE
    }
}
```

**Architecture Notes:**
- Invalidate when opening manager
- Provider state may have changed while hidden
- Ensures fresh data on open

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### QA 4: Verify performance optimization
**File:** `src/components/completion_manager.rs`

Act as an Objective QA Rust developer. Verify caching eliminates redundant calculations:

**Verification Method:**
```bash
# Check struct field added
grep -n "cached_items: Option" src/components/completion_manager.rs

# Check cache initialization
grep -n "cached_items: None" src/components/completion_manager.rs
# Expected: Multiple (new, toggle, invalidations)

# Check cache invalidation locations
grep -n "self.cached_items = None" src/components/completion_manager.rs
# Expected: 5+ occurrences (add, remove, save, toggle)

# Compile check
cargo check --message-format short --quiet

# Runtime verification (manual):
# 1. Run app with RUST_LOG=debug
# 2. Add println! to get_current_items() "Cache hit" vs "Calculating"
# 3. Open manager, verify "Calculating" once then "Cache hit" x2 per frame
```

**Expected Result:** Single calculation per frame, cache hits for subsequent calls

**DO NOT IGNORE REAL ISSUES. DO NOT FABRICATE ISSUES THAT DON'T EXIST.**

---

## ISSUE #5: REGEX ROBUSTNESS (MEDIUM)

<thinking>
- Current pattern: `[^\]]*` means "any char except ]"
- Breaks on: ["cmd[1]", "cmd[2]"] - stops at ] inside string
- Fix: Pattern that understands quoted strings
- New pattern: `(?:[^"\[\]]|"[^"]*")*`
  - `[^"\[\]]` - any char except quote, brackets
  - OR `"[^"]*"` - quoted string (anything between quotes)
  - `*` - zero or more of above
- Apply to both additional_commands and additional_keywords patterns
</thinking>

### TODO 5.1: Update additional_commands regex pattern
**File:** `src/components/completion_manager.rs`
**Line:** ~491 (save_changes method, commands pattern)

**Implementation:**
Replace pattern:
```rust
// OLD:
let commands_pattern = Regex::new(r#""additional_commands"\s*:\s*\[[^\]]*\]"#)
    .map_err(|e| format!("Regex error: {}", e))?;
```

With:
```rust
// NEW - handles quoted strings with brackets
let commands_pattern = Regex::new(r#""additional_commands"\s*:\s*\[(?:[^"\[\]]|"[^"]*")*\]"#)
    .map_err(|e| format!("Regex error: {}", e))?;
```

**Architecture Notes:**
- Improved pattern understands JSON5 string literals
- Handles edge cases: ["cmd[1]", "test]here", "normal"]
- More robust than simple character class

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 5.2: Update additional_keywords regex pattern
**File:** `src/components/completion_manager.rs`
**Line:** ~504 (save_changes method, keywords pattern)

**Implementation:**
Replace pattern:
```rust
// OLD:
let keywords_pattern = Regex::new(r#""additional_keywords"\s*:\s*\[[^\]]*\]"#)
    .map_err(|e| format!("Regex error: {}", e))?;
```

With:
```rust
// NEW - handles quoted strings with brackets
let keywords_pattern = Regex::new(r#""additional_keywords"\s*:\s*\[(?:[^"\[\]]|"[^"]*")*\]"#)
    .map_err(|e| format!("Regex error: {}", e))?;
```

**Architecture Notes:**
- Identical pattern to commands
- Consistency across both config fields

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### QA 5: Verify regex robustness
**File:** `src/components/completion_manager.rs`

Act as an Objective QA Rust developer. Verify regex handles edge cases:

**Verification Method:**
```bash
# Check both patterns updated
grep -n '\[(?:\[^"\\[\\\]\]|"[^"]*")*\\\]' src/components/completion_manager.rs
# Expected: 2 occurrences (commands and keywords)

# Compile check
cargo check --message-format short --quiet

# Create test config with edge case (manual):
cat > /tmp/test_config.json5 << 'EOF'
{
  "additional_commands": ["ls", "cmd[1]", "test]here"],
  "additional_keywords": ["kw1", "array[0]"]
}
EOF

# Test regex (Rust test recommended but not in scope per user request)
```

**Expected Result:** Regex correctly matches arrays containing strings with brackets

**DO NOT IGNORE REAL ISSUES. DO NOT FABRICATE ISSUES THAT DON'T EXIST.**

---

## ISSUE #6: FORMAT PRESERVATION (MEDIUM)

<thinking>
- Current: Hardcoded "\n      {}\n    ]" (6-space indent)
- Problem: Destroys user's 2-space, 4-space, or tab formatting
- Solution: Detect existing indentation from original file
- Detection strategy:
  - Look for existing "additional_commands" or "additional_keywords" arrays
  - Count spaces/tabs before array items
  - Use detected indentation in replacement
- Fallback: If detection fails, use 2-space (JSON5 standard)
</thinking>

### TODO 6.1: Add indentation detection helper
**File:** `src/components/completion_manager.rs`
**Line:** ~448 (before save_changes method)

**Implementation:**
```rust
/// Detects indentation style from config content
///
/// Searches for existing array formatting and extracts indent string.
/// Returns detected indentation or "  " (2 spaces) as fallback.
fn detect_indentation(content: &str) -> String {
    // Look for any array with items to detect indentation
    // Pattern: [ followed by newline, then whitespace, then quote
    let pattern = regex::Regex::new(r"\[\s*\n(\s+)\"").unwrap();
    
    if let Some(captures) = pattern.captures(content) {
        if let Some(indent) = captures.get(1) {
            return indent.as_str().to_string();
        }
    }
    
    // Fallback: JSON5 standard 2-space indent
    "  ".to_string()
}
```

**Architecture Notes:**
- Regex detects actual formatting in file
- Returns String (owned) for easy formatting
- Fallback ensures always valid
- unwrap() OK here - pattern is hardcoded and valid

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 6.2: Use detected indentation for commands formatting
**File:** `src/components/completion_manager.rs`
**Line:** ~499-508 (save_changes method, commands formatting)

**Implementation:**
Replace formatting code:
```rust
// Detect user's indentation style
let indent = detect_indentation(&result);
let item_indent = format!("  {}", indent); // One level deeper

// Format as JSON5 array with detected indentation
let commands_json = if current_commands.is_empty() {
    "[]".to_string()
} else {
    format!(
        "[\n{}{}\n{}]",
        item_indent,
        current_commands
            .iter()
            .map(|c| format!(r#""{c}""#))
            .collect::<Vec<_>>()
            .join(&format!(",\n{}", item_indent)),
        indent
    )
};
```

**Architecture Notes:**
- Detect once, use for both commands and keywords
- item_indent = base_indent + 2 spaces (array items deeper than array brackets)
- Preserves user's formatting style

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### TODO 6.3: Use detected indentation for keywords formatting
**File:** `src/components/completion_manager.rs`
**Line:** ~515-524 (save_changes method, keywords formatting)

**Implementation:**
Replace formatting code:
```rust
// Use same indentation as commands (already detected)
let keywords_json = if current_keywords.is_empty() {
    "[]".to_string()
} else {
    format!(
        "[\n{}{}\n{}]",
        item_indent,
        current_keywords
            .iter()
            .map(|k| format!(r#""{k}""#))
            .collect::<Vec<_>>()
            .join(&format!(",\n{}", item_indent)),
        indent
    )
};
```

**Architecture Notes:**
- Identical formatting to commands
- Reuses detected indent variables
- Consistent style preservation

**DO NOT MOCK, FABRICATE, FAKE or SIMULATE ANY OPERATION or DATA. Make ONLY THE MINIMAL, SURGICAL CHANGES required. Do not modify or rewrite any portion of the app outside scope.**

---

### QA 6: Verify format preservation
**File:** `src/components/completion_manager.rs`

Act as an Objective QA Rust developer. Verify user formatting is preserved:

**Verification Method:**
```bash
# Check detection function exists
grep -n "fn detect_indentation" src/components/completion_manager.rs

# Check detection is called
grep -n "detect_indentation(&result)" src/components/completion_manager.rs

# Compile check
cargo check --message-format short --quiet

# Manual test scenarios:
# 1. Create config with 2-space indent, save, verify preserved
# 2. Create config with 4-space indent, save, verify preserved
# 3. Create config with tabs, save, verify preserved
# 4. Create config with mixed indent, verify fallback to 2-space
```

**Expected Result:** User's original indentation style is preserved after save

**DO NOT IGNORE REAL ISSUES. DO NOT FABRICATE ISSUES THAT DON'T EXIST.**

---

## FINAL VERIFICATION

### TODO 7: Full integration test
**File:** `src/components/completion_manager.rs`

Act as an Objective QA Rust developer. Perform end-to-end verification:

**Verification Checklist:**
1. ✅ All borrow() calls replaced with try_borrow() (Issue #1 - already done by user)
2. ✅ Input validation prevents JSON-breaking characters (Issue #2)
3. ✅ No code duplication - single INTERNAL_COMMANDS const (Issue #3)
4. ✅ Caching eliminates redundant calculations (Issue #4)
5. ✅ Regex handles edge cases with brackets (Issue #5)
6. ✅ User's indentation style preserved (Issue #6)

**Compilation:**
```bash
cargo fmt
cargo check --message-format short --quiet
cargo build --quiet
```

**Expected:** Zero errors, zero warnings for completion_manager.rs

**Functional Testing:**
```bash
cargo run
# 1. Press Ctrl-M to open manager
# 2. Press 'a' to add command
# 3. Try: "test cmd" → rejected (spaces)
# 4. Try: "test"quote" → rejected (quotes)
# 5. Try: "test[1]" → rejected (brackets)
# 6. Try: "test-cmd" → accepted ✓
# 7. Press 's' to save
# 8. Verify config.json5 indentation unchanged
# 9. Close and reopen manager
# 10. Verify "test-cmd" appears with ★ (runtime)
```

**Performance:**
```bash
# Add debug logging to get_current_items():
# - "Cache hit" when returning cached
# - "Calculating" when computing
# Run app, open manager, verify:
# - First frame: "Calculating" x1
# - Subsequent frames: "Cache hit" x3 (sidebar, list, preview)
```

**Expected Result:** All 6 issues resolved, functionality preserved, no regressions

**DO NOT IGNORE REAL ISSUES. DO NOT FABRICATE ISSUES THAT DON'T EXIST.**

---

## COMPLETION CRITERIA

All tasks complete when:
- ✅ Issue #1: No borrow() panic risks (DONE by user)
- ✅ Issue #2: Input validation comprehensive
- ✅ Issue #3: Code duplication eliminated
- ✅ Issue #4: Performance optimized with caching
- ✅ Issue #5: Regex handles edge cases
- ✅ Issue #6: Format preservation working
- ✅ All tests pass
- ✅ Code compiles without warnings
- ✅ Cargo fmt clean
- ✅ No unwrap/expect in src/*
- ✅ Full functionality verified

**DEFINITION OF DONE:** Production-quality code that meets all CLAUDE.md standards.
