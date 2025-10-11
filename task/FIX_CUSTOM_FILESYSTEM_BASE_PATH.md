# FIX: Custom Filesystem Base Path

## STATUS: DISABLED FEATURE
## PRIORITY: LOW

---

## CORE USER OBJECTIVE

**Enable users to configure a custom base directory for filesystem path completion in the command prompt**, rather than being locked to the current working directory. This allows:
- Project-specific completions (always complete relative to project root)
- Workspace-based workflows (completion from a specific directory tree)
- Testing scenarios (controlled, predictable completion behavior)

---

## THE PROBLEM

**The `FileSystemCompletionProvider::new(base_path)` method exists but is NEVER called.**

### Current State Analysis

**Dead Code Location**: [`src/app/completion.rs:163-167`](../src/app/completion.rs#L163)

```rust
impl FileSystemCompletionProvider {
    /// Create a new file system completion provider with a custom base path
    pub fn new(base_path: std::path::PathBuf) -> Self {
        Self { base_path }
    }
}
```

**Status**: ⚠️ Fully implemented constructor but compiler warns it's never used

**Current Initialization**: [`src/app/mod.rs:98-99`](../src/app/mod.rs#L98)

```rust
// Add file system completion
let file_provider = FileSystemCompletionProvider::default();  // ❌ Always uses current_dir()
composite_provider.add_provider(Box::new(file_provider));
```

**Default Implementation**: [`src/app/completion.rs:154-160`](../src/app/completion.rs#L154)

```rust
impl Default for FileSystemCompletionProvider {
    fn default() -> Self {
        Self {
            base_path: std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")),
        }
    }
}
```

**How base_path is Used**: [`src/app/completion.rs:180-192`](../src/app/completion.rs#L180)

```rust
impl CompletionProvider for FileSystemCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let trimmed = input.trim();
        
        // Determine the directory to search and the prefix to match
        let (search_dir, prefix) = if trimmed.contains('/') {
            // User typed a path with /, use that for directory search
            let path = std::path::Path::new(trimmed);
            let dir = path.parent().unwrap_or(std::path::Path::new("."));
            let prefix = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            (dir.to_path_buf(), prefix.to_string())
        } else {
            // No path separator, use base_path for completion
            (self.base_path.clone(), trimmed.to_string())
        };
        
        // Read directory and collect matching entries...
```

**Problem Summary**: 
- Always uses `current_dir()` as base path
- No way to customize for specific project directories, network mounts, sandboxed environments, or testing
- The `new(base_path)` constructor exists but is unreachable

---

## IMPLEMENTATION SPECIFICATION

### Change 1: Add CompletionConfig Struct

**File**: [`src/config.rs`](../src/config.rs)

**Location**: After the existing `Config` struct definition (around line 15-21)

**Pattern to Follow**: Study existing config patterns:
```rust
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub keybindings: KeyBindings,
    #[serde(default)]
    pub styles: Styles,
}
```

**New Code to Add**:
```rust
#[derive(Clone, Debug, Default, Deserialize)]
pub struct CompletionConfig {
    /// Custom base path for file system completion
    /// If None, uses current_dir()
    /// Supports:
    /// - Absolute paths: "/path/to/project"
    /// - Tilde expansion: "~/projects/myapp" (requires shellexpand or manual expansion)
    /// - Relative paths: "src" (relative to cwd)
    #[serde(default)]
    pub filesystem_base_path: Option<String>,
}
```

**Update Config Struct**:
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

**Path Expansion Note**: The codebase uses `dirs_next::home_dir()` for home directory resolution (see [`src/app/mod.rs:131-132`](../src/app/mod.rs#L131)). For tilde expansion in filesystem_base_path, consider adding basic expansion:

```rust
/// Expand tilde in path string
fn expand_tilde(path: &str) -> PathBuf {
    if path.starts_with("~/") {
        if let Some(home) = dirs_next::home_dir() {
            return home.join(&path[2..]);
        }
    }
    PathBuf::from(path)
}
```

### Change 2: Update Provider Initialization

**File**: [`src/app/mod.rs`](../src/app/mod.rs)

**Location**: Around line 98-99, in the `App::new()` method

**Current Code**:
```rust
// Add file system completion
let file_provider = FileSystemCompletionProvider::default();
composite_provider.add_provider(Box::new(file_provider));
```

**Replace With**:
```rust
// Add file system completion
let file_provider = if let Some(ref base_path_str) = config.completion.filesystem_base_path {
    // Use custom base path from config
    let base_path = if base_path_str.starts_with("~/") {
        // Expand tilde to home directory
        if let Some(home) = dirs_next::home_dir() {
            home.join(&base_path_str[2..])
        } else {
            PathBuf::from(base_path_str)
        }
    } else {
        PathBuf::from(base_path_str)
    };
    
    // Validate path exists and is a directory (optional but recommended)
    if base_path.exists() && base_path.is_dir() {
        FileSystemCompletionProvider::new(base_path)
    } else {
        tracing::warn!(
            "Configured filesystem_base_path '{}' does not exist or is not a directory, using default",
            base_path_str
        );
        FileSystemCompletionProvider::default()
    }
} else {
    // Use default (current_dir)
    FileSystemCompletionProvider::default()
};
composite_provider.add_provider(Box::new(file_provider));
```

**Simplified Version** (without validation):
```rust
// Add file system completion
let file_provider = if let Some(ref base_path_str) = config.completion.filesystem_base_path {
    let base_path = PathBuf::from(base_path_str);
    FileSystemCompletionProvider::new(base_path)
} else {
    FileSystemCompletionProvider::default()
};
composite_provider.add_provider(Box::new(file_provider));
```

### Change 3: Update Default Config File

**File**: [`.config/config.json5`](../.config/config.json5)

**Current Structure**:
```json5
{
  "keybindings": { ... },
  "styles": { ... }
}
```

**Add completion Section** (after styles):
```json5
{
  "keybindings": { ... },
  "styles": { ... },
  "completion": {
    // Custom base path for file system completion
    // If not set or commented out, uses current working directory
    // Examples:
    //   - Absolute: "/Users/username/projects/myapp"
    //   - Tilde:    "~/projects/myapp"
    //   - Relative: "src" (relative to where cyterm is launched)
    // filesystem_base_path: "/path/to/project"
  }
}
```

---

## OPTIONAL ENHANCEMENT: Environment Variable Support

Add environment variable override that takes precedence over config file.

**File**: [`src/app/mod.rs`](../src/app/mod.rs) (same location as Change 2)

**Enhanced Version**:
```rust
// Add file system completion with env var support
let file_provider = if let Ok(base_path_str) = std::env::var("CYTERM_COMPLETION_BASE_PATH") {
    // Environment variable takes precedence
    let base_path = PathBuf::from(base_path_str);
    tracing::info!("Using filesystem base path from env: {}", base_path.display());
    FileSystemCompletionProvider::new(base_path)
} else if let Some(ref base_path_str) = config.completion.filesystem_base_path {
    // Fall back to config file
    let base_path = PathBuf::from(base_path_str);
    tracing::info!("Using filesystem base path from config: {}", base_path.display());
    FileSystemCompletionProvider::new(base_path)
} else {
    // Use default (current_dir)
    FileSystemCompletionProvider::default()
};
composite_provider.add_provider(Box::new(file_provider));
```

**Usage**:
```bash
CYTERM_COMPLETION_BASE_PATH=/tmp cargo run
```

---

## CODE PATTERNS & ARCHITECTURE NOTES

### Completion Provider Architecture

The completion system uses a composite pattern (see [`src/app/completion.rs:226-246`](../src/app/completion.rs#L226)):

```rust
pub struct CompositeCompletionProvider {
    providers: Vec<Box<dyn CompletionProvider>>,
}
```

Currently combines:
1. **BasicCompletionProvider** - Internal commands (/jobs, /help, etc.) and common shell keywords
2. **FileSystemCompletionProvider** - File and directory path completion

### How Completion Works

1. User types text in command prompt
2. Presses Tab key → triggers `Action::CommandComplete`
3. App calls `completion_provider.generate_completions(input)`
4. Each provider in composite generates candidates
5. Results merged and displayed to user

### FileSystemCompletionProvider Logic

- If input contains `/`: Use that path's parent directory for search
- If input is plain text: Use `base_path` field for search
- **This is where custom base_path matters!**

Example:
- base_path = `/projects/myapp`
- User types `src` + Tab
- Searches `/projects/myapp/src*` for matches
- Without custom base_path, would search `./src*` (current directory)

---

## MANUAL VERIFICATION PROCEDURE

### Test 1: Config File Based

```bash
# 1. Edit .config/config.json5
cat >> .config/config.json5 << 'EOF'
{
  "keybindings": { ... },
  "styles": { ... },
  "completion": {
    "filesystem_base_path": "/tmp"
  }
}
EOF

# 2. Build and run
cargo build
cargo run

# 3. In cyterm prompt, type any text and press Tab
# Expected: Shows files from /tmp/ regardless of current directory

# 4. Change to different directory: cd /home
# 5. Type text and press Tab again
# Expected: Still shows completions from /tmp/, not /home
```

### Test 2: Environment Variable (if implemented)

```bash
# 1. Run with custom base path
CYTERM_COMPLETION_BASE_PATH=/usr/local cargo run

# 2. In the app, press Tab for file completion
# Expected: Shows files from /usr/local

# 3. Check logs for confirmation
# Expected: "Using filesystem base path from env: /usr/local"
```

### Test 3: Tilde Expansion (if implemented)

```json5
{
  "completion": {
    "filesystem_base_path": "~/Documents"
  }
}
```

Expected: Expands to `/Users/username/Documents` on macOS/Linux, `C:\Users\username\Documents` on Windows

### Test 4: Invalid Path Handling (if validation implemented)

```json5
{
  "completion": {
    "filesystem_base_path": "/this/does/not/exist"
  }
}
```

Expected: 
- Warning in logs: "Configured filesystem_base_path ... does not exist"
- Falls back to default behavior (current_dir)

---

## DEFINITION OF DONE

- ✅ `CompletionConfig` struct added to `src/config.rs` with `filesystem_base_path: Option<String>`
- ✅ `completion: CompletionConfig` field added to `Config` struct with `#[serde(default)]`
- ✅ Provider initialization in `src/app/mod.rs` updated to call `new(base_path)` when config option is set
- ✅ Default config file `.config/config.json5` updated with `completion` section and examples
- ✅ Manual testing confirms custom base path works as expected
- ✅ No compiler warnings about unused `new()` method
- ✅ `cargo check --message-format short --quiet` passes without warnings

**Optional** (if implemented):
- ✅ Environment variable `CYTERM_COMPLETION_BASE_PATH` support
- ✅ Tilde expansion for home directory paths
- ✅ Path validation with warning logs for invalid paths

---

## FILES TO MODIFY

### Required Changes

1. **`src/config.rs`** 
   - Add `CompletionConfig` struct (~10 lines)
   - Add `completion` field to `Config` struct (1 line)
   
2. **`src/app/mod.rs`** 
   - Replace provider initialization with conditional logic (5-10 lines, or 20-25 with validation)
   
3. **`.config/config.json5`** 
   - Add `completion` section with examples (5-8 lines)

**Total Core Changes**: ~20-30 lines across 3 files

### Optional Enhancements

- Tilde expansion helper function (~8 lines in config.rs or app/mod.rs)
- Path validation logic (~6 lines in app/mod.rs)
- Environment variable support (~3 additional lines)

**Total with Enhancements**: ~40-50 lines

---

## ARCHITECTURAL CONSIDERATIONS

### Why Option<String> Instead of PathBuf?

Config uses serde for JSON5 deserialization. String is easier to deserialize from config files than PathBuf. Convert to PathBuf at usage time in app initialization.

### Why Not Make Provider Mutable?

Current design: Providers are immutable after creation, wrapped in `Box<dyn CompletionProvider>`. This is simpler and thread-safe. Adding runtime base path changes (e.g., `/setbasepath` command) would require significant refactoring to make provider mutable or recreate it.

### Config Loading Order

From [`src/config.rs:36-57`](../src/config.rs#L36):
1. Parse default embedded config (`include_str!("../.config/config.json5")`)
2. Load user config files if they exist (config.json5, config.json, config.yaml, etc.)
3. Merge user config with defaults
4. For missing keys in user config, defaults are preserved via `#[serde(default)]`

This means if user doesn't specify `completion.filesystem_base_path`, it will be `None` (Option's default).

### Path Resolution Strategy

Recommended handling for filesystem_base_path value:
1. **Environment variable** (highest priority, if implemented)
2. **Config file value** (if set)
3. **Tilde expansion** (if path starts with ~/...)4. **Relative vs Absolute paths**
   - Absolute paths: Start with `/` (Unix) or drive letter (Windows)
   - Relative paths: Resolved relative to cyterm's launch directory
   - Tilde paths: `~/foo` expands to `$HOME/foo`

### Integration with Existing Completion System

The `CompositeCompletionProvider` merges results from all providers:
- `/jobs`, `/help` from BasicCompletionProvider
- File paths from FileSystemCompletionProvider
- Results are deduplicated and sorted

Changing base_path only affects FileSystemCompletionProvider, not command completion.

---

## REFERENCE LINKS

### Source Code Citations

- **FileSystemCompletionProvider struct**: [`src/app/completion.rs:151-152`](../src/app/completion.rs#L151)
- **Unused new() constructor**: [`src/app/completion.rs:163-167`](../src/app/completion.rs#L163)
- **Default implementation**: [`src/app/completion.rs:154-160`](../src/app/completion.rs#L154)
- **Completion logic using base_path**: [`src/app/completion.rs:180-192`](../src/app/completion.rs#L180)
- **Provider initialization**: [`src/app/mod.rs:98-99`](../src/app/mod.rs#L98)
- **Config struct pattern**: [`src/config.rs:15-21`](../src/config.rs#L15)
- **Default config file**: [`.config/config.json5`](../.config/config.json5)
- **home_dir usage example**: [`src/app/mod.rs:131-132`](../src/app/mod.rs#L131)

### Codebase Patterns Used

- **Config deserialization**: Uses `serde` with `#[serde(default)]` for optional fields
- **Path handling**: Uses `dirs_next::home_dir()` for home directory resolution
- **Logging**: Uses `tracing::warn!()` and `tracing::info!()` macros
- **Error handling**: Uses `color_eyre::Result` and `ok_or_else()` patterns

---

## IMPLEMENTATION NOTES

### Minimal Implementation (Simplest Path)

If you want the absolute minimum change:

1. Add to `src/config.rs`:
```rust
#[derive(Clone, Debug, Default, Deserialize)]
pub struct CompletionConfig {
    #[serde(default)]
    pub filesystem_base_path: Option<String>,
}

// Then add to Config struct:
#[serde(default)]
pub completion: CompletionConfig,
```

2. Change in `src/app/mod.rs:98-99`:
```rust
let file_provider = match config.completion.filesystem_base_path {
    Some(ref path) => FileSystemCompletionProvider::new(PathBuf::from(path)),
    None => FileSystemCompletionProvider::default(),
};
```

3. Add to `.config/config.json5`:
```json5
"completion": {
  // filesystem_base_path: "/path/to/base"
}
```

**Total: ~15 lines of code**

### Robust Implementation (Recommended)

Includes path validation, tilde expansion, and helpful logging. See "Change 2" section above.

**Total: ~40 lines of code**

---

## QUESTIONS & EDGE CASES

### Q: What happens if user sets filesystem_base_path to non-existent directory?

**A**: Depends on implementation:
- **Without validation**: `std::fs::read_dir()` will fail silently, no completions shown
- **With validation**: Falls back to default behavior with warning log

### Q: Can user set filesystem_base_path at runtime?

**A**: Not with current architecture. Would require:
1. Making providers mutable
2. Adding a `/setbasepath <path>` command
3. Ability to recreate/replace the provider in App state

Out of scope for this task.

### Q: What if user types absolute path in prompt (e.g., `/usr/bin/ls`)?

**A**: The completion logic already handles this! See [`src/app/completion.rs:183-186`](../src/app/completion.rs#L183):
```rust
let (search_dir, prefix) = if trimmed.contains('/') {
    let path = std::path::Path::new(trimmed);
    let dir = path.parent().unwrap_or(std::path::Path::new("."));
    ...
```
When input contains `/`, it uses that path's parent directory, ignoring base_path.

### Q: Does this affect command completion (/jobs, /help)?

**A**: No. This only affects FileSystemCompletionProvider. BasicCompletionProvider is unaffected.

### Q: Should relative paths in config be supported?

**A**: Yes. `PathBuf::from("src")` creates a relative path resolved from cyterm's launch directory. This works but may be confusing to users if they launch cyterm from different directories.

### Q: Performance impact?

**A**: Negligible. Path resolution happens once at startup. Completion performance is dominated by `std::fs::read_dir()` calls, which are unchanged.

---

## RELATED TASKS

### Future Enhancements (Out of Scope)

1. **Multiple base paths**: Allow completion from multiple directories
   ```json5
   "filesystem_base_paths": ["/usr/local", "~/projects", "./vendor"]
   ```

2. **Pattern-based filtering**: Exclude certain paths from completion
   ```json5
   "exclude_patterns": ["node_modules", ".git", "target"]
   ```

3. **Smart completion**: Detect git repos and auto-set base_path to repo root

4. **Runtime commands**: 
   - `/setbasepath <path>` - Change base path temporarily
   - `/resetbasepath` - Reset to default

5. **Per-mode base paths**: Different base_paths for Command vs Jobs mode

All of these would require more extensive refactoring and are not part of this task.

---

## COMPLIANCE WITH CONVENTIONS

This task follows project conventions from [`CLAUDE.md`](../CLAUDE.md):

- ✅ **Minimal code**: Only ~20-40 lines changed across 3 files
- ✅ **Production quality**: No TODOs, no suppressed warnings, proper error handling
- ✅ **Uses existing patterns**: Follows Config struct pattern from codebase
- ✅ **Real world ready**: Path validation, logging, tilde expansion
- ✅ **No unnecessary features**: Scope limited to enabling the existing `new()` method
- ✅ **Proper error handling**: No unwrap() in production code, uses Result patterns
- ✅ **Style compliance**: snake_case, proper use of modules
- ✅ **Will pass cargo check**: All warnings resolved, not suppressed

---

## SUMMARY

**What**: Enable the unused `FileSystemCompletionProvider::new(base_path)` constructor by adding config support

**Why**: Allow users to customize the base directory for file path completion instead of always using current_dir()

**How**: Add CompletionConfig to config system, update provider initialization to use new() when config is set

**Effort**: Low (~30 minutes of implementation + 15 minutes of testing)

**Risk**: Very low - isolated change, preserves default behavior when config not set

**Value**: Enables project-specific workflows and testing scenarios

---

## END OF SPECIFICATION

This task specification is complete and ready for implementation. All source code locations are cited with exact line numbers and relative file paths.