# MIGRATE_6: CLI and Logging Infrastructure Migration

## STATUS: Ready for Implementation  
## PRIORITY: Medium - Independent Feature
## DEPENDS ON: None

---

## CORE OBJECTIVE

**Add structured file-based logging with CLI verbosity control to enable professional debugging and log file sharing.**

### What's Already Complete ✅

Good news! Much of the infrastructure is already in place:

- ✅ Config helpers exist in [`src/config.rs`](../src/config.rs#L25-L133):
  - `get_data_dir()` (line 111)
  - `get_config_dir()` (line 120)  
  - `PROJECT_NAME` (line 25)
  - `DATA_FOLDER`, `CONFIG_FOLDER` (lines 26-33)
  
- ✅ CLI args partially implemented in [`src/main.rs`](../src/main.rs#L22-35):
  - `tick_rate` (line 31)
  - `frame_rate` (line 34)
  - `command` (line 27)

- ✅ Executor already uses tracing:
  - [`src/executor/job_runner.rs:12`](../src/executor/job_runner.rs#L12): `use tracing::{debug, error, info, warn}`
  - [`src/executor/terminal.rs:14`](../src/executor/terminal.rs#L14): `use tracing::error`

- ✅ All dependencies present in [`Cargo.toml`](../Cargo.toml):
  - `clap = { version = "4.5.36", features = ["derive"] }`
  - `tracing = "0.1.41"`
  - `tracing-error = "0.2.1"`
  - `tracing-subscriber = { version = "0.3.19", features = ["env-filter", "serde"] }`
  - `lazy_static = "1.5.0"`
  - `directories = "6.0.0"`

### What's Missing ❌

- ❌ No verbose/quiet CLI flags
- ❌ No logging initialization (tracing goes nowhere currently)
- ❌ 4 `eprintln!` calls in [`src/app/mod.rs`](../src/app/mod.rs) (lines 121, 210, 538, 660)
- ❌ No persistent log file at `~/.local/share/cyterm/cyterm.log`

---

## RESEARCH FINDINGS

### Current State Analysis

**File: [`src/main.rs`](../src/main.rs) (73 lines)**

Current Args struct (lines 22-35):
```rust
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Optional command to run immediately
    #[arg(short, long)]
    command: Option<String>,

    /// Tick rate (logic updates per second)
    #[arg(short, long, default_value_t = 4.0)]
    tick_rate: f64,

    /// Frame rate (renders per second)
    #[arg(short, long, default_value_t = 60.0)]
    frame_rate: f64,
}
```

**Good:** Already has tick_rate, frame_rate, command  
**Missing:** verbose/quiet flags

**File: [`src/app/mod.rs`](../src/app/mod.rs) (687 lines)**

4 eprintln! occurrences that need replacement:

1. **Line 121** - Command history load error:
   ```rust
   eprintln!("Note: Could not load command history: {}", e);
   ```
   → Should be: `tracing::info!("Could not load command history: {}", e);`

2. **Line 210** - Command history save warning:
   ```rust
   eprintln!("Warning: Failed to save command history: {}", e);
   ```
   → Should be: `tracing::warn!("Failed to save command history: {}", e);`

3. **Line 538** - UI render error:
   ```rust
   eprintln!("UI render error: {}", e);
   ```
   → Should be: `tracing::error!("UI render error: {}", e);`

4. **Line 660** - Command send error:
   ```rust
   eprintln!("Failed to send command to session: {}", e);
   ```
   → Should be: `tracing::error!("Failed to send command to session: {}", e);`

### Reference Implementation

**Source: [`src3/cli.rs`](../src3/cli.rs) (17 lines)**

```rust
use clap::Parser;

#[derive(Parser, Debug)]
#[command(author, version, about)]
pub struct Cli {
    /// Tick rate, i.e. number of ticks per second
    #[arg(short, long, value_name = "FLOAT", default_value_t = 4.0)]
    pub tick_rate: f64,

    /// Frame rate, i.e. number of frames per second
    #[arg(short, long, value_name = "FLOAT", default_value_t = 60.0)]
    pub frame_rate: f64,
}
```

**Note:** We'll extend this with verbose/quiet and command flags.

**Source: [`src3/logging.rs`](../src3/logging.rs) (37 lines)**

```rust
use color_eyre::Result;
use tracing_error::ErrorLayer;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::config;

lazy_static::lazy_static! {
    pub static ref LOG_ENV: String = format!("{}_LOG_LEVEL", config::PROJECT_NAME.clone());
    pub static ref LOG_FILE: String = format!("{}.log", env!("CARGO_PKG_NAME"));
}

pub fn init() -> Result<()> {
    let directory = config::get_data_dir();
    std::fs::create_dir_all(directory.clone())?;
    let log_path = directory.join(LOG_FILE.clone());
    let log_file = std::fs::File::create(log_path)?;
    
    let env_filter = EnvFilter::builder()
        .with_default_directive(tracing::Level::INFO.into());
    
    // Respects RUST_LOG or CYTERM_LOG_LEVEL
    let env_filter = env_filter
        .try_from_env()
        .or_else(|_| env_filter.with_env_var(LOG_ENV.clone()).from_env())?;
    
    let file_subscriber = fmt::layer()
        .with_file(true)
        .with_line_number(true)
        .with_writer(log_file)
        .with_target(false)
        .with_ansi(false)
        .with_filter(env_filter);
    
    tracing_subscriber::registry()
        .with(file_subscriber)
        .with(ErrorLayer::default())
        .try_init()?;
    
    Ok(())
}
```

**Key Features:**
- Logs to `~/.local/share/cyterm/cyterm.log` (uses existing `get_data_dir()`)
- Respects `RUST_LOG` and `CYTERM_LOG_LEVEL` environment variables
- File-based (won't interfere with TUI)
- Includes file names and line numbers
- Default level: INFO

**We'll extend this to accept CLI args for verbosity.**

---

## IMPLEMENTATION GUIDE

### Step 1: Create CLI Module

**File:** `src/cli.rs` (NEW - ~30 lines)

Extend src3's CLI with verbose/quiet/command flags:

```rust
use clap::Parser;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    /// Increase logging verbosity
    /// 
    /// Use multiple times for more verbosity:
    /// -v: DEBUG level
    /// -vv: TRACE level
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Decrease logging verbosity
    /// 
    /// Use multiple times for less verbosity:
    /// -q: WARN level only
    /// -qq: ERROR level only
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub quiet: u8,

    /// Tick rate (logic updates per second)
    #[arg(short, long, value_name = "FLOAT", default_value_t = 4.0)]
    pub tick_rate: f64,

    /// Frame rate (renders per second)
    #[arg(short, long, value_name = "FLOAT", default_value_t = 60.0)]
    pub frame_rate: f64,

    /// Optional command to run immediately
    #[arg(short, long)]
    pub command: Option<String>,
}
```

**Key Points:**
- Combines all existing Args fields
- Adds verbose/quiet using `ArgAction::Count` for `-vv` style
- Maintains all existing functionality

### Step 2: Create Logging Module

**File:** `src/logging.rs` (NEW - ~60 lines)

Extend src3's logging to accept CLI args:

```rust
use color_eyre::Result;
use tracing_error::ErrorLayer;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::{cli::Cli, config};

lazy_static::lazy_static! {
    pub static ref LOG_ENV: String = format!("{}_LOG_LEVEL", config::PROJECT_NAME.clone());
    pub static ref LOG_FILE: String = format!("{}.log", env!("CARGO_PKG_NAME"));
}

/// Initialize logging based on CLI arguments
pub fn init(cli: &Cli) -> Result<()> {
    let directory = config::get_data_dir();
    std::fs::create_dir_all(directory.clone())?;
    let log_path = directory.join(LOG_FILE.clone());
    let log_file = std::fs::File::create(log_path)?;

    // Determine log level from CLI args
    let default_level = if cli.verbose > 0 {
        match cli.verbose {
            1 => tracing::Level::DEBUG,
            _ => tracing::Level::TRACE,  // 2 or more -v flags
        }
    } else if cli.quiet > 0 {
        match cli.quiet {
            1 => tracing::Level::WARN,
            _ => tracing::Level::ERROR,  // 2 or more -q flags
        }
    } else {
        tracing::Level::INFO  // Default
    };

    let env_filter = EnvFilter::builder()
        .with_default_directive(default_level.into());

    // Environment variables can still override CLI
    // Priority: RUST_LOG > CYTERM_LOG_LEVEL > CLI flags
    let env_filter = env_filter
        .try_from_env()
        .or_else(|_| env_filter.with_env_var(LOG_ENV.clone()).from_env())
        .unwrap_or_else(|_| EnvFilter::new(default_level.to_string()));

    let file_subscriber = fmt::layer()
        .with_file(true)
        .with_line_number(true)
        .with_writer(log_file)
        .with_target(false)
        .with_ansi(false)
        .with_filter(env_filter);

    tracing_subscriber::registry()
        .with(file_subscriber)
        .with(ErrorLayer::default())
        .try_init()?;

    Ok(())
}
```

**Key Features:**
- Accepts `&Cli` to determine log level
- CLI flags override default (INFO)
- Environment variables override CLI
- Priority: `RUST_LOG` > `CYTERM_LOG_LEVEL` > `-v/-q` > INFO

### Step 3: Update Main

**File:** `src/main.rs`

**Change 1:** Add module declarations (after line 1):
```rust
mod action;
mod app;
mod cli;           // ← ADD THIS
mod components;
mod config;
mod executor;
mod highlighting;
mod logging;       // ← ADD THIS
mod message;
mod tui;
mod ui;
```

**Change 2:** Replace Args with cli::Cli (lines 22-35):
```rust
// DELETE OLD Args struct (lines 22-35)

// No replacement needed - we're using cli::Cli directly
```

**Change 3:** Update main function (lines 54-73):
```rust
#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    // Initialize error handling
    setup()?;

    // Parse command-line arguments
    let cli = cli::Cli::parse();  // ← CHANGED from Args::parse()

    // Initialize logging based on CLI verbosity
    logging::init(&cli)?;  // ← ADD THIS

    // Log startup
    tracing::info!("Starting {} v{}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));  // ← ADD THIS
    tracing::debug!("CLI args: {:?}", cli);  // ← ADD THIS

    // Load configuration from file (with embedded defaults as fallback)
    let config = Config::new().wrap_err("Failed to load configuration")?;

    // Create app with custom rates and initial command
    let mut app = App::new_with_rates(
        cli.tick_rate,    // ← CHANGED from args.tick_rate
        cli.frame_rate,   // ← CHANGED from args.frame_rate
        cli.command,      // ← CHANGED from args.command
        config
    )?;

    // Run the application (all logic now in App::run)
    app.run().await?;

    Ok(())
}
```

**Changes Summary:**
1. `Args::parse()` → `cli::Cli::parse()`
2. Add `logging::init(&cli)?`
3. Add startup logging
4. `args.*` → `cli.*`

### Step 4: Update App Module

**File:** `src/app/mod.rs`

**Change 1:** Add tracing import (after line 1):
```rust
use color_eyre::Result;
use std::{collections::HashMap, time::Instant};
use tracing::{debug, error, info, trace, warn};  // ← ADD THIS

use crate::action::Action;
use crate::components::Component;
```

**Change 2:** Replace eprintln! calls:

**Line 121:**
```rust
// OLD:
eprintln!("Note: Could not load command history: {}", e);

// NEW:
tracing::info!("Could not load command history: {}", e);
```

**Line 210:**
```rust
// OLD:
eprintln!("Warning: Failed to save command history: {}", e);

// NEW:
tracing::warn!("Failed to save command history: {}", e);
```

**Line 538:**
```rust
// OLD:
eprintln!("UI render error: {}", e);

// NEW:
tracing::error!("UI render error: {}", e);
```

**Line 660:**
```rust
// OLD:
eprintln!("Failed to send command to session: {}", e);

// NEW:
tracing::error!("Failed to send command to session: {}", e);
```

---

## CODE PATTERNS

### Pattern 1: Log Level Selection

**CLI-Based Verbosity:**
```rust
// User controls verbosity at startup
cargo run             // INFO level (default)
cargo run -- -v       // DEBUG level
cargo run -- -vv      // TRACE level  
cargo run -- -q       // WARN level
cargo run -- -qq      // ERROR level only
```

**Environment Variable Override:**
```bash
RUST_LOG=debug cargo run      # DEBUG regardless of CLI flags
CYTERM_LOG_LEVEL=trace cargo run  # TRACE regardless of CLI flags
```

**Priority:** `RUST_LOG` > `CYTERM_LOG_LEVEL` > CLI flags > INFO

### Pattern 2: Structured Logging

**Bad (current):**
```rust
eprintln!("Error: {}", e);  // Goes to stderr, no structure
println!("Debug: foo = {}", foo);  // No log level
```

**Good (target):**
```rust
tracing::error!("Failed to start job: {}", e);  // ERROR level, logged to file
tracing::debug!("Processing: foo = {}", foo);  // DEBUG level, only with -v
tracing::trace!("Detail: {}", val);  // TRACE level, only with -vv
```

### Pattern 3: Log File Location

**Automatic XDG compliance:**
```rust
let log_path = config::get_data_dir().join("cyterm.log");
// On Linux/macOS: ~/.local/share/cyterm/cyterm.log
// On Windows: %APPDATA%\cyterm\cyterm.log
// Override: CYTERM_DATA=/custom/path
```

**Log file features:**
- Includes timestamps
- Includes file:line numbers
- Plain text (no ANSI codes)
- Rotates on each startup (new file)

---

## IMPLEMENTATION SEQUENCE

### Phase 1: Create Modules (15 min)

```bash
# Create cli.rs
touch src/cli.rs
# Copy content from Step 1

# Create logging.rs
touch src/logging.rs
# Copy content from Step 2

# Verify compilation
cargo check
```

### Phase 2: Update Main (10 min)

```bash
# Edit src/main.rs
# - Add mod declarations
# - Replace Args with cli::Cli
# - Add logging::init(&cli)?
# - Update cli.* references

# Verify compilation
cargo check
```

### Phase 3: Update App (5 min)

```bash
# Edit src/app/mod.rs
# - Add tracing import
# - Replace 4 eprintln! with tracing::*!

# Verify compilation
cargo check
```

### Phase 4: Integration Testing (10 min)

```bash
# Build
cargo build

# Test basic run
cargo run

# Check log file created
ls -lh ~/.local/share/cyterm/cyterm.log

# Test verbose logging
cargo run -- -v
tail ~/.local/share/cyterm/cyterm.log

# Test very verbose
cargo run -- -vv
tail ~/.local/share/cyterm/cyterm.log

# Test quiet mode
cargo run -- -q
tail ~/.local/share/cyterm/cyterm.log

# Test help
cargo run -- --help

# Verify all CLI args work
cargo run -- --tick-rate 10 --frame-rate 120 --command "echo test" -vv
```

---

## DEFINITION OF DONE

### Code Changes

- [ ] `src/cli.rs` exists with Cli struct
- [ ] `src/logging.rs` exists with init(&Cli) function
- [ ] `src/main.rs` uses `cli::Cli::parse()`
- [ ] `src/main.rs` calls `logging::init(&cli)?`
- [ ] `src/app/mod.rs` has tracing import
- [ ] All 4 `eprintln!` replaced with `tracing::*!` in app/mod.rs

### Functional Tests

**CLI Arguments:**
- [ ] `cargo run -- --help` shows all options including -v/-q
- [ ] `cargo run -- --version` shows version
- [ ] `cargo run -- -v` runs with DEBUG logging
- [ ] `cargo run -- -vv` runs with TRACE logging
- [ ] `cargo run -- -q` runs with WARN logging
- [ ] `cargo run -- --tick-rate 10 --frame-rate 120` uses custom rates
- [ ] `cargo run -- --command "echo test"` executes command

**Logging:**
- [ ] Log file created at `~/.local/share/cyterm/cyterm.log`
- [ ] Log file contains startup message
- [ ] Log file shows timestamps
- [ ] Log file shows file:line numbers
- [ ] `-v` shows DEBUG messages
- [ ] `-vv` shows TRACE messages  
- [ ] Default shows only INFO/WARN/ERROR
- [ ] No eprintln! output (except panic hook)

### Verification Commands

```bash
# Check modules exist
test -f src/cli.rs && echo "cli.rs exists ✓"
test -f src/logging.rs && echo "logging.rs exists ✓"

# Check main.rs uses cli::Cli
grep -q "cli::Cli::parse()" src/main.rs && echo "Uses cli::Cli ✓"
grep -q "logging::init(&cli)" src/main.rs && echo "Initializes logging ✓"

# Check no eprintln! in app/mod.rs
! grep -q "eprintln!" src/app/mod.rs && echo "No eprintln! in app ✓"

# Check tracing import in app/mod.rs
grep -q "use tracing" src/app/mod.rs && echo "Has tracing import ✓"

# Check log file created
cargo run &
sleep 2
pkill cyrun
test -f ~/.local/share/cyterm/cyterm.log && echo "Log file created ✓"

# Check log file content
grep -q "Starting cyterm" ~/.local/share/cyterm/cyterm.log && echo "Has startup log ✓"
```

---

## EXPECTED RESULTS

### Before Migration

**CLI:**
```bash
$ cargo run -- --help
Usage: cyrun [OPTIONS]

Options:
  -c, --command <COMMAND>      Optional command to run immediately
  -t, --tick-rate <FLOAT>      Tick rate (logic updates per second) [default: 4.0]
  -f, --frame-rate <FLOAT>     Frame rate (renders per second) [default: 60.0]
  -h, --help                   Print help
  -V, --version                Print version
```

**Issues:**
- No verbosity control
- No log file
- eprintln! goes to stderr (interferes with TUI)
- No way to debug issues

### After Migration

**CLI:**
```bash
$ cargo run -- --help
Usage: cyrun [OPTIONS]

Options:
  -v, --verbose                Increase logging verbosity
  -q, --quiet                  Decrease logging verbosity
  -t, --tick-rate <FLOAT>      Tick rate (logic updates per second) [default: 4.0]
  -f, --frame-rate <FLOAT>     Frame rate (renders per second) [default: 60.0]
  -c, --command <COMMAND>      Optional command to run immediately
  -h, --help                   Print help
  -V, --version                Print version
```

**Benefits:**
- ✅ Verbosity control via `-v`, `-vv`, `-q`, `-qq`
- ✅ Log file at `~/.local/share/cyterm/cyterm.log`
- ✅ No stderr pollution (logs go to file)
- ✅ Can share log files for debugging
- ✅ Professional CLI experience

**Log File Example:**
```
2025-10-11T18:30:45.123456Z  INFO cyterm: Starting cyterm v0.1.0
2025-10-11T18:30:45.124123Z DEBUG cyterm: CLI args: Cli { verbose: 1, quiet: 0, tick_rate: 4.0, frame_rate: 60.0, command: None }
2025-10-11T18:30:45.125789Z  INFO cyterm::executor: Job started: id=abc123, command="echo test"
2025-10-11T18:30:45.130456Z DEBUG cyterm::executor: Processing output: 5 bytes
2025-10-11T18:30:45.135123Z  INFO cyterm::executor: Job completed: id=abc123, status=Completed
```

---

## NOTES

### What's Already Done

**NO NEED TO:**
- ❌ Add config helpers (already exist in src/config.rs)
- ❌ Add tick_rate/frame_rate CLI args (already exist in src/main.rs)
- ❌ Add tracing to executor (already using tracing)
- ❌ Modify Cargo.toml (all dependencies present)

**ONLY NEED TO:**
- ✅ Create `src/cli.rs` (extend existing Args)
- ✅ Create `src/logging.rs` (adapt from src3)
- ✅ Update `src/main.rs` (use cli::Cli, init logging)
- ✅ Update `src/app/mod.rs` (replace 4 eprintln!)

### Complexity Assessment

**Low Complexity:**
- Only 2 new files (~90 lines total)
- Only 4 eprintln! to replace
- All infrastructure already present
- Clear reference implementation in src3

**Estimated Time:** 30-40 minutes total

### Common Pitfalls

1. **Calling tracing before init()** → Messages go nowhere
   - Solution: Call `logging::init(&cli)?` early in main()

2. **Using eprintln! in TUI app** → Breaks UI  
   - Solution: Use `tracing::*!` which goes to file

3. **Wrong log level** → Too verbose or too quiet
   - Solution: Test with `-v`, `-vv`, `-q` flags

4. **Forgetting to update cli.* references** → Compile error
   - Solution: Change all `args.*` to `cli.*`

---

## FILE MODIFICATION SUMMARY

### Files to CREATE:
1. `src/cli.rs` (~30 lines) - Extended CLI args with verbose/quiet
2. `src/logging.rs` (~60 lines) - CLI-aware logging initialization

### Files to MODIFY:
3. `src/main.rs` (~10 lines changed):
   - Add mod declarations (2 lines)
   - Use cli::Cli::parse() (1 line)
   - Add logging::init(&cli)? (1 line)
   - Add startup logging (2 lines)
   - Update args.* → cli.* (4 lines)

4. `src/app/mod.rs` (~5 lines changed):
   - Add tracing import (1 line)
   - Replace 4 eprintln! with tracing::*! (4 lines)

### Files UNCHANGED:
- ✅ `src/config.rs` (helpers already exist)
- ✅ `src/executor/*` (already using tracing)
- ✅ `Cargo.toml` (dependencies present)

**Total Changes:** ~90 new lines, ~15 modified lines across 4 files.
