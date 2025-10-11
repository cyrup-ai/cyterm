# FIX: Dynamic Command Addition

## STATUS: DISABLED FEATURE
## PRIORITY: MEDIUM

---

## CORE OBJECTIVE

**Enable the unused `add_command()` and `add_keyword()` methods by loading custom commands and keywords from the config file at application startup.**

This is NOT a new feature - it's wiring up existing, fully-implemented methods that are currently generating compiler warnings because they're never called.

---

## THE PROBLEM

### Unused Methods Generate Warnings

**File**: [`src/app/completion.rs:90-97`](../src/app/completion.rs#L90)

```rust
/// Add a custom command to the completion provider
pub fn add_command(&mut self, command: String) {
    self.commands.insert(command);
}

/// Add a custom keyword to the completion provider
pub fn add_keyword(&mut self, keyword: String) {
    self.keywords.insert(keyword);
}
```

**Status**: ⚠️ Fully implemented but never called, causing compiler warnings

### Current Initialization Always Uses Defaults

**File**: [`src/app/mod.rs:95-103`](../src/app/mod.rs#L95)

```rust
// Setup composite completion provider
let mut composite_provider = CompositeCompletionProvider::new();

// Add command completion (internal commands, keywords)
let command_provider = BasicCompletionProvider::default();  // ❌ Always uses hardcoded defaults
composite_provider.add_provider(Box::new(command_provider));

// Add file system completion
let file_provider = FileSystemCompletionProvider::default();
composite_provider.add_provider(Box::new(file_provider));
```

**Problem**: The `BasicCompletionProvider::default()` implementation in [`src/app/completion.rs:17-76`](../src/app/completion.rs#L17) hardcodes internal commands (/jobs, /help, etc.) and common keywords (ls, cd, fn, let, etc.). There's no mechanism to extend this list with user-specific commands.

### No Config Schema for Custom Completions

**File**: [`src/config.rs:13-17`](../src/config.rs#L13)

```rust
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub keybindings: KeyBindings,
    #[serde(default)]
    pub styles: Styles,
    // ❌ Missing: completion config
}
```

**Current config file**: [`.config/config.json5`](../.config/config.json5) has only `keybindings` and `styles` sections.

---

## RESEARCH FINDINGS

### Existing Codebase Analysis

✅ **Completion System** ([`src/app/completion.rs`](../src/app/completion.rs)):
- `BasicCompletionProvider` with `add_command()` and `add_keyword()` methods fully implemented
- Methods accept `String` arguments and insert into internal `HashSet<String>` collections
- Composite provider pattern already supports multiple providers
- File system completion provider already exists and works

✅ **Config Infrastructure** ([`src/config.rs`](../src/config.rs)):
- JSON5 config loading with serde deserialization
- Nested config structs with `#[serde(default)]` attributes
- Existing patterns: `KeyBindings` and `Styles` structs
- Config passed to `App::new()` at startup ([`src/app/mod.rs:56`](../src/app/mod.rs#L56))

✅ **App Initialization** ([`src/app/mod.rs:56-130`](../src/app/mod.rs#L56)):
- Config is available during provider initialization
- Providers are created and configured before App struct is built
- Pattern: Create provider, customize it, then add to composite

🔍 **Verified Non-Existence**:
- No existing `config.completion` implementation (searched entire src/)
- No existing `custom_commands` or `custom_keywords` fields
- No conflicting implementations to refactor around

### Default Commands & Keywords Currently Hardcoded

**Commands** (slash commands from completion.rs:20-33):
```rust
"/jobs", "/logs", "/repl", "/help", "/clear", "/quit",
":j", ":l", ":r", ":h", ":c", ":q"
```

**Keywords** (shell commands + Rust keywords from completion.rs:37-71):
```rust
// Shell: ls, cd, pwd, echo, cat, grep, find, mkdir, rm, cp, mv, touch
// Rust: fn, let, mut, const, static, pub, struct, enum, impl, trait, match, if, else, for, while, loop, return, use, mod, crate
```

Users may want to add their own frequently-used commands like `docker`, `kubectl`, `cargo`, `npm`, etc.

---

## SOLUTION: Config-Based Loading (RECOMMENDED)

### Why Config-Based?

1. ✅ Simplest implementation (~30 lines of code)
2. ✅ Follows existing patterns (keybindings, styles)
3. ✅ Persistent across sessions
4. ✅ No runtime state management needed
5. ✅ Declarative and easy to understand

### Alternative NOT Recommended: Slash Commands

Adding `/addcmd` and `/addkw` runtime commands would require:
- Refactoring composite provider to expose inner providers mutably
- Runtime state synchronization
- Persistence mechanism to save additions
- ~100+ lines of code with architectural changes

**Verdict**: Config-based approach is superior for this use case.

---

## IMPLEMENTATION SPECIFICATION

### Change 1: Add CompletionConfig to Config Struct

**File**: [`src/config.rs`](../src/config.rs)

**Location**: After line 17 (inside Config struct)

**Add field**:
```rust
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub keybindings: KeyBindings,
    #[serde(default)]
    pub styles: Styles,
    #[serde(default)]
    pub completion: CompletionConfig,  // ← ADD THIS LINE
}
```

**Location**: After Config struct definition (around line 19)

**Add struct**:
```rust
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CompletionConfig {
    #[serde(default)]
    pub custom_commands: Vec<String>,
    
    #[serde(default)]
    pub custom_keywords: Vec<String>,
}
```

**Note**: Add `Serialize` to the derive macro (also import it: `use serde::{Deserialize, Serialize};` if not already present).

**Lines changed**: +12 lines

---

### Change 2: Use add_command() and add_keyword() During Initialization

**File**: [`src/app/mod.rs`](../src/app/mod.rs)

**Location**: Lines 95-103 (completion provider initialization)

**Replace**:
```rust
// Setup composite completion provider
let mut composite_provider = CompositeCompletionProvider::new();

// Add command completion (internal commands, keywords)
let command_provider = BasicCompletionProvider::default();
composite_provider.add_provider(Box::new(command_provider));

// Add file system completion
let file_provider = FileSystemCompletionProvider::default();
composite_provider.add_provider(Box::new(file_provider));
```

**With**:
```rust
// Setup composite completion provider
let mut composite_provider = CompositeCompletionProvider::new();

// Add command completion (internal commands, keywords, plus custom from config)
let mut command_provider = BasicCompletionProvider::default();

// Add custom commands from config
for cmd in &config.completion.custom_commands {
    command_provider.add_command(cmd.clone());
}

// Add custom keywords from config
for kw in &config.completion.custom_keywords {
    command_provider.add_keyword(kw.clone());
}

composite_provider.add_provider(Box::new(command_provider));

// Add file system completion
let file_provider = FileSystemCompletionProvider::default();
composite_provider.add_provider(Box::new(file_provider));
```

**Key changes**:
1. Make `command_provider` mutable (`let mut`)
2. Add two loops to call `add_command()` and `add_keyword()`
3. Insert loops BEFORE adding provider to composite

**Lines changed**: +10 lines

---

### Change 3: Update Config File with Completion Section

**File**: [`.config/config.json5`](../.config/config.json5)

**Location**: End of file (after closing brace of styles section, before final closing brace)

**Add** (with proper JSON5 formatting):
```json5
  },
  "completion": {
    // Custom commands for tab completion
    // Add your frequently used commands here
    "custom_commands": [
      // Examples (uncomment to enable):
      // "docker",
      // "kubectl",
      // "cargo",
      // "npm",
      // "git",
      // "python",
      // "node"
    ],
    
    // Custom keywords for tab completion
    // Add your frequently used keywords here
    "custom_keywords": [
      // Examples (uncomment to enable):
      // "async",
      // "await",
      // "tokio",
      // "serde"
    ]
  }
}
```

**Important**: Ensure proper JSON5 syntax:
- Add comma after previous section's closing brace
- Maintain consistent indentation (2 spaces)
- Keep final closing brace on new line

**Lines changed**: +25 lines

---

## DEFINITION OF DONE

### Code Changes Complete

- ✅ `CompletionConfig` struct added to `src/config.rs`
- ✅ `Config` struct includes `completion` field
- ✅ `App::new()` calls `add_command()` for each custom command
- ✅ `App::new()` calls `add_keyword()` for each custom keyword
- ✅ `.config/config.json5` includes `completion` section with examples

### Compiler Requirements Met

- ✅ `cargo check --message-format short --quiet` passes with NO warnings
- ✅ No unused method warnings for `add_command()` or `add_keyword()`
- ✅ `cargo build` completes successfully

### Manual Verification (Example Test Sequence)

1. **Edit config file**:
```bash
# Edit .config/config.json5 and uncomment example commands
# Uncomment: "docker", "kubectl"
```

2. **Build and run**:
```bash
cargo build
cargo run
```

3. **Test completions** (in cyterm command prompt):
- Type `do` and press `Tab` → Should show `docker` in completions
- Type `ku` and press `Tab` → Should show `kubectl` in completions
- Type `async` and press `Tab` → Should complete if added to keywords

### Expected Behavior

When user adds custom commands/keywords to config:
1. ✅ Commands load at startup
2. ✅ Tab completion includes custom entries
3. ✅ Completions work alongside builtin commands
4. ✅ No runtime errors or warnings

---

## FILES TO MODIFY

### Summary

1. **src/config.rs** - Add `CompletionConfig` struct and field (~12 lines)
2. **src/app/mod.rs** - Call `add_command()` and `add_keyword()` during init (~10 lines)
3. **.config/config.json5** - Add example completion section (~25 lines)

**Total Changes**: ~47 lines across 3 files

### Detailed File Changes

#### 1. src/config.rs (Lines 13-19)
```diff
  #[derive(Clone, Debug, Default, Deserialize)]
  pub struct Config {
      #[serde(default)]
      pub keybindings: KeyBindings,
      #[serde(default)]
      pub styles: Styles,
+     #[serde(default)]
+     pub completion: CompletionConfig,
  }

+ #[derive(Clone, Debug, Default, Serialize, Deserialize)]
+ pub struct CompletionConfig {
+     #[serde(default)]
+     pub custom_commands: Vec<String>,
+     
+     #[serde(default)]
+     pub custom_keywords: Vec<String>,
+ }
```

#### 2. src/app/mod.rs (Lines 95-103)
```diff
  // Setup composite completion provider
  let mut composite_provider = CompositeCompletionProvider::new();

  // Add command completion (internal commands, keywords)
- let command_provider = BasicCompletionProvider::default();
+ let mut command_provider = BasicCompletionProvider::default();
+
+ // Add custom commands from config
+ for cmd in &config.completion.custom_commands {
+     command_provider.add_command(cmd.clone());
+ }
+
+ // Add custom keywords from config
+ for kw in &config.completion.custom_keywords {
+     command_provider.add_keyword(kw.clone());
+ }
+
  composite_provider.add_provider(Box::new(command_provider));
```

#### 3. .config/config.json5 (End of file)
```diff
      "job_failed_fg": "red bold",
      "job_cancelled_fg": "gray"
    }
- }
+ },
+ "completion": {
+   "custom_commands": [],
+   "custom_keywords": []
+ }
  }
```

---

## PATTERNS & CONVENTIONS

### Following CLAUDE.md Conventions

✅ **Minimal Code**: Only ~47 lines needed for full implementation
✅ **Production Quality**: No TODOs, no suppressed warnings, clean implementation
✅ **No Extra Features**: Not adding tests, benchmarks, or documentation beyond what's needed
✅ **Interface First**: Config-based approach is intuitive for users
✅ **Compiler Clean**: Will resolve all warnings without suppression

### Code Patterns Used

- **Config pattern**: Matches existing `keybindings` and `styles` structs
- **Initialization pattern**: Customize provider before adding to composite
- **Serde defaults**: Use `#[serde(default)]` for optional fields
- **Vector iteration**: Standard Rust for-loop with reference and clone

---

## QUESTIONS & CLARIFICATIONS

### Q: Should we validate custom commands/keywords?

**A**: No validation needed. Users can add any strings - invalid ones simply won't match anything. The completion system already handles empty results gracefully.

### Q: Should we deduplicate with builtin commands?

**A**: No. The `HashSet` in `BasicCompletionProvider` automatically deduplicates. If a user adds "ls" (which is already builtin), the `insert()` call is a no-op.

### Q: Should we support wildcards or regex patterns?

**A**: No. Keep it simple - exact string matches only. This follows the KISS principle and matches existing behavior.

### Q: What about command aliases?

**A**: Out of scope. Users can add multiple strings if they want aliases (e.g., both "docker" and "dk").

---

## RELATED CODE REFERENCES

### Completion System
- [`src/app/completion.rs`](../src/app/completion.rs) - Full completion provider implementation
- [`src/app/completion.rs:17-97`](../src/app/completion.rs#L17) - BasicCompletionProvider with add methods
- [`src/app/completion.rs:99-151`](../src/app/completion.rs#L99) - CompletionProvider trait implementation
- [`src/app/completion.rs:232-264`](../src/app/completion.rs#L232) - CompositeCompletionProvider

### Config System
- [`src/config.rs:13-17`](../src/config.rs#L13) - Config struct definition
- [`src/config.rs:38-80`](../src/config.rs#L38) - Config loading from file
- [`.config/config.json5`](../.config/config.json5) - User config file

### App Initialization
- [`src/app/mod.rs:56-130`](../src/app/mod.rs#L56) - App::new() method
- [`src/app/mod.rs:95-103`](../src/app/mod.rs#L95) - Provider initialization

### Command Handling
- [`src/app/commands.rs`](../src/app/commands.rs) - Slash command processing
- [`src/types.rs`](../src/types.rs) - CommandHistory, Completions types

---

## IMPLEMENTATION CHECKLIST

- [ ] Add `Serialize` import to config.rs if not present
- [ ] Add `CompletionConfig` struct to config.rs
- [ ] Add `completion` field to `Config` struct
- [ ] Make `command_provider` mutable in mod.rs
- [ ] Add loop calling `add_command()` for each custom command
- [ ] Add loop calling `add_keyword()` for each custom keyword
- [ ] Add completion section to .config/config.json5
- [ ] Run `cargo fmt`
- [ ] Run `cargo check --message-format short --quiet`
- [ ] Verify no warnings about unused methods
- [ ] Build with `cargo build`
- [ ] Test with `cargo run`
- [ ] Manually verify tab completion includes custom entries
