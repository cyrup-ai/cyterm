# MIGRATE_6: CLI and Logging Infrastructure Migration

## STATUS: Ready for Implementation
## DEPENDS ON: None (independent migration, can be done anytime)

---

## CORE OBJECTIVE

**Add structured CLI argument parsing and file-based logging infrastructure from `src3/` to enable debug modes, configurable log levels, and professional command-line experience.**

### Why This Matters

The current `src/main.rs` has:
- Minimal CLI args (only `--command`, line 34-36)
- No logging infrastructure
- 8 instances of `eprintln!()` scattered throughout (lines 98, 121, 152, 211, 226, 239, etc.)
- No way to control verbosity
- No debug mode
- No persistent logs

The `src3/` architecture provides:
- ✅ Full CLI argument parsing with clap (tick-rate, frame-rate, etc.)
- ✅ Structured file-based logging to `~/.local/share/cyterm/cyterm.log`
- ✅ Configurable log levels via CLI (`-v`, `-vv`, `-q`)
- ✅ Separation of logs from terminal output
- ✅ Professional debug experience

**Benefits:**
- Users can debug issues by sharing log files
- Developers can add detailed tracing without cluttering UI
- Log levels control verbosity (INFO → DEBUG → TRACE)
- Professional CLI experience with `--help`, `--version`

---

## SOURCE CODE ANALYSIS

### Current State (`src/main.rs`)

**Line 30-36: Minimal Args**
```rust
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Optional command to run immediately
    #[arg(short, long)]
    command: Option<String>,
}
```

**Problem:** No support for tick-rate, frame-rate, verbosity, or other options.

**Lines 98, 121, 152, 211, 226, 239: Scattered Error Handling**
```rust
eprintln!("Warning: Failed to save command history: {}", e);
eprintln!("UI render error: {}", e);
eprintln!("Warning: Failed to poll events: {}", e);
eprintln!("Warning: Failed to save command history: {}", e);
eprintln!("Failed to send command to session: {}", e);
eprintln!("Warning: Failed to read event: {}", e);
```

**Problem:**
- Goes to stderr (mixes with terminal UI)
- No timestamps
- No log levels
- No persistent storage
- Can't control verbosity

**Executor Already Uses Tracing!**

Good news: [`src/executor/job_runner.rs:12`](../src/executor/job_runner.rs#L12) and [`src/executor/terminal.rs:14`](../src/executor/terminal.rs#L14) already import and use tracing:

```rust
use tracing::{debug, error, info, warn};  // job_runner.rs
use tracing::error;  // terminal.rs
```

But there's **no logging initialization**, so these traces go nowhere!

### Target Architecture (`src3/`)

**CLI Module (`src3/cli.rs` - 16 lines)**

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

**Simple and focused!** Just tick/frame rates. We'll extend this.

**Logging Module (`src3/logging.rs` - 36 lines)**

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

    // Respects RUST_LOG or <PROJECT_NAME>_LOG_LEVEL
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
- Logs to `~/.local/share/cyterm/cyterm.log` (via `config::get_data_dir()`)
- Respects `RUST_LOG` environment variable
- Also respects `CYTERM_LOG_LEVEL` env var
- File-based (doesn't pollute terminal)
- Includes file names and line numbers
- Uses `ErrorLayer` for better error traces

**Config Module Helpers (`src3/config.rs:97-121`)**

```rust
lazy_static! {
    pub static ref PROJECT_NAME: String = env!("CARGO_CRATE_NAME").to_uppercase().to_string();
    pub static ref DATA_FOLDER: Option<PathBuf> =
        env::var(format!("{}_DATA", PROJECT_NAME.clone()))
            .ok()
            .map(PathBuf::from);
}

pub fn get_data_dir() -> PathBuf {
    let directory = if let Some(s) = DATA_FOLDER.clone() {
        s
    } else if let Some(proj_dirs) = project_directory() {
        proj_dirs.data_local_dir().to_path_buf()
    } else {
        PathBuf::from(".").join(".data")
    };
    directory
}

fn project_directory() -> Option<ProjectDirs> {
    ProjectDirs::from("com", "kdheepak", env!("CARGO_PKG_NAME"))
}
```

**Smart directory resolution:**
1. Check `CYTERM_DATA` env var
2. Use XDG dirs (`~/.local/share/cyterm/`)
3. Fallback to `./.data/`

---

## CURRENT STATE ANALYSIS

### Dependencies Already Available

**From `Cargo.toml`:**
```toml
clap = { version = "4.5.36", features = ["derive"] }  ✅
clap_complete = "4.5.47"  ✅
tracing = "0.1.41"  ✅
tracing-error = "0.2.1"  ✅
tracing-subscriber = { version = "0.3.19", features = ["env-filter", "serde"] }  ✅
directories = "6.0.0"  ✅
lazy_static = "1.5.0"  ✅
```

**All dependencies are already present! No Cargo.toml changes needed!**

### What Needs to Change

**Files to CREATE:**
1. `src/cli.rs` - NEW (copy from src3, extend)
2. `src/logging.rs` - NEW (copy from src3, adapt)

**Files to UPDATE:**
3. `src/main.rs` - Add CLI parsing, initialize logging, remove eprintln!
4. `src/config.rs` - Add get_data_dir(), PROJECT_NAME (if missing)
5. `src/app/mod.rs` - Replace eprintln! with tracing (line 86, 253)

**Files Already Good:**
- ✅ `src/executor/job_runner.rs` - Already uses tracing!
- ✅ `src/executor/terminal.rs` - Already uses tracing!

---

## DETAILED IMPLEMENTATION PLAN

### Phase 1: Add Config Helpers (if needed)

**File:** `src/config.rs`

**Check if `get_data_dir()` exists:**
```bash
grep -q "pub fn get_data_dir" src/config.rs
```

**If NOT present, add to end of file:**

```rust
use directories::ProjectDirs;
use lazy_static::lazy_static;
use std::env;
use std::path::PathBuf;

lazy_static! {
    pub static ref PROJECT_NAME: String = env!("CARGO_CRATE_NAME").to_uppercase().to_string();
    pub static ref DATA_FOLDER: Option<PathBuf> =
        env::var(format!("{}_DATA", PROJECT_NAME.clone()))
            .ok()
            .map(PathBuf::from);
    pub static ref CONFIG_FOLDER: Option<PathBuf> =
        env::var(format!("{}_CONFIG", PROJECT_NAME.clone()))
            .ok()
            .map(PathBuf::from);
}

/// Get the data directory for the application
pub fn get_data_dir() -> PathBuf {
    let directory = if let Some(s) = DATA_FOLDER.clone() {
        s
    } else if let Some(proj_dirs) = project_directory() {
        proj_dirs.data_local_dir().to_path_buf()
    } else {
        PathBuf::from(".").join(".data")
    };
    directory
}

/// Get the config directory for the application
pub fn get_config_dir() -> PathBuf {
    let directory = if let Some(s) = CONFIG_FOLDER.clone() {
        s
    } else if let Some(proj_dirs) = project_directory() {
        proj_dirs.config_local_dir().to_path_buf()
    } else {
        PathBuf::from(".").join(".config")
    };
    directory
}

fn project_directory() -> Option<ProjectDirs> {
    ProjectDirs::from("com", "kdheepak", env!("CARGO_PKG_NAME"))
}
```

**Note:** If `src/config.rs` already has these (check first!), skip this step.

### Phase 2: Create CLI Module

**File:** `src/cli.rs` (NEW)

```rust
use clap::Parser;

#[derive(Parser, Debug)]
#[command(author, version, about)]
pub struct Cli {
    /// Increase logging verbosity (-v, -vv, -vvv for DEBUG, TRACE)
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub verbose: u8,

    /// Decrease logging verbosity (-q, -qq for WARN, ERROR)
    #[arg(short, long, action = clap::ArgAction::Count)]
    pub quiet: u8,

    /// Tick rate, i.e. number of ticks per second
    #[arg(short, long, value_name = "FLOAT", default_value_t = 4.0)]
    pub tick_rate: f64,

    /// Frame rate, i.e. number of frames per second
    #[arg(short, long, value_name = "FLOAT", default_value_t = 60.0)]
    pub frame_rate: f64,

    /// Optional command to run immediately
    #[arg(short, long)]
    pub command: Option<String>,
}
```

**Key Features:**
- `verbose` and `quiet` use `ArgAction::Count` for `-vvv` support
- Includes tick_rate and frame_rate from src3
- Includes command from current src/main.rs
- All in one clean structure

**Add to `src/main.rs` (after line 8):**
```rust
mod cli;
```

### Phase 3: Create Logging Module

**File:** `src/logging.rs` (NEW)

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
            _ => tracing::Level::TRACE,
        }
    } else if cli.quiet > 0 {
        match cli.quiet {
            1 => tracing::Level::WARN,
            _ => tracing::Level::ERROR,
        }
    } else {
        tracing::Level::INFO
    };

    let env_filter = EnvFilter::builder()
        .with_default_directive(default_level.into());

    // Environment variables override CLI args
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

**Enhancements over src3:**
- Takes `&Cli` parameter for CLI-based log level
- `-v` → DEBUG, `-vv` → TRACE
- `-q` → WARN, `-qq` → ERROR
- Default → INFO
- Still respects `RUST_LOG` and `CYTERM_LOG_LEVEL` env vars

**Add to `src/main.rs` (after line 8):**
```rust
mod logging;
```

### Phase 4: Update Main Function

**File:** `src/main.rs`

**Step 4.1: Replace Args struct (lines 30-36)**

**DELETE:**
```rust
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Optional command to run immediately
    #[arg(short, long)]
    command: Option<String>,
}
```

**This is now redundant - we have `cli::Cli`!**

**Step 4.2: Update main() function (lines 56-106)**

**Current:**
```rust
#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    // Initialize error handling
    setup()?;
    let args = Args::parse();

    // Terminal setup (lines 62-66)
    enable_raw_mode()?;
    // ... rest ...
}
```

**Replace with:**
```rust
#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    // Initialize error handling
    setup()?;

    // Parse CLI arguments
    let cli = cli::Cli::parse();

    // Initialize logging BEFORE any tracing calls
    logging::init(&cli)?;

    // Log startup
    tracing::info!(
        "Starting {} v{}",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION")
    );
    tracing::debug!("CLI args: {:?}", cli);

    // Terminal setup
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    // App setup
    let config = Config::default();
    let mut app = App::new(config);
    let (job_runner, job_rx) = JobRunner::new();
    let session_id = job_runner.create_session("default".to_string()).await?;

    // Handle --command flag
    if let Some(cmd) = cli.command {
        tracing::info!("Executing command from CLI: {}", cmd);
        job_runner.send_to_session(&session_id, cmd).await.ok();
    }

    // Run app
    let res = run_app(&mut terminal, &mut app, job_rx, job_runner, session_id).await;

    // Cleanup
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    // Save history (with tracing)
    if let Err(e) = app.save_history() {
        tracing::warn!("Failed to save command history: {}", e);
    }

    res
}
```

**Key Changes:**
- Use `cli::Cli::parse()` instead of `Args::parse()`
- Call `logging::init(&cli)?` early
- Add startup logging
- Access command via `cli.command` instead of `args.command`

**Step 4.3: Replace eprintln! with tracing**

**Line 98:**
```rust
// OLD:
eprintln!("Warning: Failed to save command history: {}", e);

// NEW:
tracing::warn!("Failed to save command history: {}", e);
```

**Line 121:**
```rust
// OLD:
eprintln!("UI render error: {}", e);

// NEW:
tracing::error!("UI render error: {}", e);
```

**Line 152:**
```rust
// OLD:
eprintln!("Warning: Failed to poll events: {}", e);

// NEW:
tracing::warn!("Failed to poll events: {}", e);
```

**Line 211:**
```rust
// OLD:
eprintln!("Warning: Failed to save command history: {}", e);

// NEW:
tracing::warn!("Failed to save command history: {}", e);
```

**Line 226:**
```rust
// OLD:
eprintln!("Failed to send command to session: {}", e);

// NEW:
tracing::error!("Failed to send command to session: {}", e);
```

**Line 239:**
```rust
// OLD:
eprintln!("Warning: Failed to read event: {}", e);

// NEW:
tracing::warn!("Failed to read event: {}", e);
```

### Phase 5: Update App Module

**File:** `src/app/mod.rs`

**Line 86:**
```rust
// OLD:
eprintln!("Note: Could not load command history: {}", e);

// NEW:
tracing::info!("Could not load command history: {}", e);
```

**Line 253:**
```rust
// OLD:
eprintln!("Warning: Failed to save command history: {}", e);

// NEW:
tracing::warn!("Failed to save command history: {}", e);
```

**Add import at top (after line 1):**
```rust
use tracing::{debug, error, info, trace, warn};
```

### Phase 6: Add Tracing Throughout (Optional Enhancement)

**Add strategic debug/trace points for better debugging:**

**In `src/app/mod.rs`, method `handle_action()`:**
```rust
pub fn handle_action(&mut self, action: Action) -> color_eyre::Result<()> {
    tracing::trace!("Handling action: {:?}", action);  // NEW

    match action {
        Action::InsertChar(c) => {
            tracing::debug!("Inserting character: {:?}", c);  // NEW
            self.insert_char(c);
        }
        // ... rest
    }
}
```

**In `src/executor/job_runner.rs`, method `send_to_session()`:**
```rust
pub async fn send_to_session(&self, session_id: &str, command: String) -> Result<()> {
    tracing::info!("Sending command to session {}: {}", session_id, command);  // NEW
    // ... rest
}
```

**These are already present in executor! Just verify they work after init.**

---

## IMPLEMENTATION SEQUENCE

### Step 1: Verify Config Helpers (5 min)

```bash
# Check if get_data_dir exists
grep -q "pub fn get_data_dir" src/config.rs
echo $?  # 0 = exists, 1 = missing

# If missing (exit code 1), add helpers from Phase 1
```

### Step 2: Create CLI Module (5 min)

```bash
# Create new file
touch src/cli.rs

# Copy content from Phase 2 implementation plan
# (See Phase 2 above for full content)

# Add mod declaration to main.rs
echo "mod cli;" >> src/main.rs  # (Actually insert after line 8)

# Verify compilation
cargo check --message-format short --quiet
```

### Step 3: Create Logging Module (10 min)

```bash
# Create new file
touch src/logging.rs

# Copy content from Phase 3 implementation plan
# (See Phase 3 above for full content)

# Add mod declaration to main.rs
echo "mod logging;" >> src/main.rs  # (Actually insert after line 8)

# Verify compilation
cargo check --message-format short --quiet
```

### Step 4: Update Main Function (15 min)

Edit `src/main.rs`:
1. Remove `Args` struct (lines 30-36)
2. Update `main()` to use `cli::Cli::parse()`
3. Add `logging::init(&cli)?` call
4. Replace all 6 `eprintln!` with `tracing::*!`
5. Update `args.command` to `cli.command`

```bash
# Verify compilation
cargo check --message-format short --quiet
```

### Step 5: Update App Module (5 min)

Edit `src/app/mod.rs`:
1. Add tracing import at top
2. Replace 2 `eprintln!` with `tracing::*!`

```bash
# Verify compilation
cargo check --message-format short --quiet
```

### Step 6: Integration Testing (15 min)

```bash
# Build
cargo build

# Test basic run
cargo run

# Test help
cargo run -- --help

# Test version
cargo run -- --version

# Test verbose logging
cargo run -- -v

# Test very verbose
cargo run -- -vvv

# Test quiet mode
cargo run -- -q

# Test custom rates
cargo run -- --tick-rate 10 --frame-rate 120

# Test command flag
cargo run -- --command "echo hello"

# Check log file created
ls -lh ~/.local/share/cyterm/cyterm.log

# View log file
tail -f ~/.local/share/cyterm/cyterm.log
```

### Step 7: Verify Tracing Works (10 min)

```bash
# Run with verbose logging
cargo run -- -vv

# In another terminal, watch logs
tail -f ~/.local/share/cyterm/cyterm.log

# Verify you see:
# - INFO messages (startup, job events)
# - DEBUG messages (with -v)
# - TRACE messages (with -vv)
# - File names and line numbers
# - Timestamps
```

---

## KEY PATTERNS TO FOLLOW

### Pattern 1: CLI-Based Configuration

**Bad (current):**
```rust
struct Args {
    command: Option<String>,
}
// Hardcoded tick/frame rates
```

**Good (target):**
```rust
#[derive(Parser, Debug)]
#[command(author, version, about)]
pub struct Cli {
    pub verbose: u8,
    pub quiet: u8,
    pub tick_rate: f64,
    pub frame_rate: f64,
    pub command: Option<String>,
}
// All configurable via CLI
```

**Why:** Professional CLI tools are configurable.

### Pattern 2: Structured Logging

**Bad (current):**
```rust
eprintln!("Error: {}", e);  // Goes to stderr, mixes with UI
println!("Debug: foo = {}", foo);  // No log level
```

**Good (target):**
```rust
tracing::error!("Failed to start job: {}", e);  // ERROR level
tracing::debug!("Processing: foo = {}", foo);  // DEBUG level, only with -v
```

**Why:** Structured logs can be filtered, searched, and analyzed.

### Pattern 3: Log Level Control

**Bad (current):**
```rust
// All errors printed, no way to control
eprintln!("Warning: {}", e);
```

**Good (target):**
```rust
// User controls verbosity
tracing::trace!("...");  // Only with -vv
tracing::debug!("...");  // Only with -v
tracing::info!("...");   // Default
tracing::warn!("...");   // Always (unless -q)
tracing::error!("...");  // Always (unless -qq)
```

**Why:** Developers get detail when debugging, users don't get spammed.

### Pattern 4: Persistent Logs

**Bad (current):**
```rust
eprintln!("Error: {}", e);
// Lost when terminal closes
```

**Good (target):**
```rust
tracing::error!("Error: {}", e);
// Written to ~/.local/share/cyterm/cyterm.log
// Persists across sessions
// Can be shared for debugging
```

**Why:** Users can share logs to report bugs.

---

## CRITICAL MIGRATION NOTES

### What Gets Added Where

**NEW `src/cli.rs`:**
- `Cli` struct with all CLI args
- Uses clap derive macros
- ~25 lines

**NEW `src/logging.rs`:**
- `init(&Cli)` function
- File-based logging setup
- CLI-based log level determination
- ~55 lines

**MODIFIED `src/config.rs`:**
- Add `get_data_dir()` if missing
- Add `PROJECT_NAME` lazy_static
- Add `project_directory()` helper
- ~30 lines added (if missing)

**MODIFIED `src/main.rs`:**
- Remove `Args` struct
- Use `cli::Cli::parse()`
- Call `logging::init(&cli)?`
- Replace 6 `eprintln!` with `tracing::*!`
- ~10 lines changed

**MODIFIED `src/app/mod.rs`:**
- Add tracing import
- Replace 2 `eprintln!` with `tracing::*!`
- ~2 lines changed

### Dependencies

**All already present!** No changes to `Cargo.toml` needed:
- ✅ `clap = { version = "4.5.36", features = ["derive"] }`
- ✅ `tracing = "0.1.41"`
- ✅ `tracing-error = "0.2.1"`
- ✅ `tracing-subscriber = { version = "0.3.19", features = ["env-filter", "serde"] }`
- ✅ `directories = "6.0.0"`
- ✅ `lazy_static = "1.5.0"`

### Common Pitfalls

1. **Calling tracing before init()** → Messages go nowhere
   - Solution: Call `logging::init(&cli)?` early in main()

2. **Using eprintln! in TUI app** → Breaks UI
   - Solution: Use `tracing::*!` which goes to file

3. **Forgetting to use cli.command** → Command flag breaks
   - Solution: Replace `args.command` with `cli.command`

4. **Wrong log level** → Too verbose or too quiet
   - Solution: Test with `-v`, `-vv`, `-q` flags

5. **Missing get_data_dir()** → Compile error in logging.rs
   - Solution: Add config helpers from Phase 1

---

## EXPECTED RESULTS

### Before Migration

**CLI:**
```bash
$ cyterm --help
Usage: cyterm [OPTIONS]

Options:
  -c, --command <COMMAND>  Optional command to run immediately
  -h, --help              Print help
  -V, --version           Print version
```

**Logging:**
- No log file
- Errors go to stderr
- No verbosity control
- No debug mode

**Files:**
- `src/main.rs`: 245 lines, 8x `eprintln!`
- `src/app/mod.rs`: 527 lines, 2x `eprintln!`
- No `src/cli.rs`
- No `src/logging.rs`

### After Migration

**CLI:**
```bash
$ cyterm --help
Usage: cyterm [OPTIONS]

Options:
  -v, --verbose              Increase logging verbosity (-v, -vv, -vvv for DEBUG, TRACE)
  -q, --quiet                Decrease logging verbosity (-q, -qq for WARN, ERROR)
  -t, --tick-rate <FLOAT>    Tick rate, i.e. number of ticks per second [default: 4.0]
  -f, --frame-rate <FLOAT>   Frame rate, i.e. number of frames per second [default: 60.0]
  -c, --command <COMMAND>    Optional command to run immediately
  -h, --help                 Print help
  -V, --version              Print version
```

**Logging:**
- ✅ Log file at `~/.local/share/cyterm/cyterm.log`
- ✅ Structured format with timestamps
- ✅ File/line numbers
- ✅ Verbosity control via CLI
- ✅ Debug/trace modes

**Files:**
- `src/main.rs`: ~250 lines, 0x `eprintln!`, uses `tracing::*!`
- `src/app/mod.rs`: ~530 lines, 0x `eprintln!`, uses `tracing::*!`
- `src/cli.rs`: ~25 lines (NEW)
- `src/logging.rs`: ~55 lines (NEW)

**Log File Example:**
```
2025-10-11T18:30:45.123456Z  INFO cyterm: Starting cyterm v0.1.0
2025-10-11T18:30:45.124123Z DEBUG cyterm: CLI args: Cli { verbose: 1, quiet: 0, tick_rate: 4.0, frame_rate: 60.0, command: None }
2025-10-11T18:30:45.125789Z  INFO cyterm::executor: Job started: id=abc123, command="echo test"
2025-10-11T18:30:45.130456Z DEBUG cyterm::executor: Processing output: 5 bytes
2025-10-11T18:30:45.135123Z  INFO cyterm::executor: Job completed: id=abc123, status=Completed
```

---

## DEFINITION OF DONE

### Code Metrics

```bash
# New modules exist
test -f src/cli.rs
test -f src/logging.rs

# Main uses new CLI
grep -q "cli::Cli::parse()" src/main.rs
grep -q "logging::init(&cli)" src/main.rs

# No more eprintln! (except in setup panic hook)
eprintln_count=$(grep -r "eprintln!" src/ | grep -v "panic" | wc -l)
test $eprintln_count -eq 0

# Using tracing instead
grep -q "tracing::" src/main.rs
grep -q "tracing::" src/app/mod.rs

# Config has helpers (if they weren't there before)
grep -q "pub fn get_data_dir" src/config.rs
```

### Functional Tests

**CLI Arguments:**
- [ ] `cyterm --help` shows all options
- [ ] `cyterm --version` shows version
- [ ] `cyterm -v` runs with DEBUG logging
- [ ] `cyterm -vv` runs with TRACE logging
- [ ] `cyterm -q` runs with WARN logging
- [ ] `cyterm --tick-rate 10` uses custom tick rate
- [ ] `cyterm --frame-rate 120` uses custom frame rate
- [ ] `cyterm --command "echo test"` executes command

**Logging:**
- [ ] Log file created at `~/.local/share/cyterm/cyterm.log`
- [ ] Log file contains startup message
- [ ] Log file shows timestamps
- [ ] Log file shows file:line numbers
- [ ] `-v` shows DEBUG messages
- [ ] `-vv` shows TRACE messages
- [ ] Default shows only INFO/WARN/ERROR
- [ ] `-q` shows only WARN/ERROR
- [ ] `-qq` shows only ERROR

**No Regressions:**
- [ ] Application still starts normally
- [ ] Terminal UI works correctly
- [ ] Commands execute properly
- [ ] Job tracking works
- [ ] History is saved
- [ ] All existing features work

### Architecture Validation

- [ ] `cli::Cli` struct exists with all args
- [ ] `logging::init()` function exists
- [ ] `config::get_data_dir()` function exists (or added)
- [ ] All `eprintln!` replaced with `tracing::*!`
- [ ] Logging initialized before any tracing calls
- [ ] CLI args passed through to app/tui (future work)

---

## USAGE EXAMPLES

### Example 1: Normal Development

```bash
# Run with default settings
cargo run

# View logs in real-time
tail -f ~/.local/share/cyterm/cyterm.log
```

### Example 2: Debugging Issues

```bash
# Run with verbose logging
cargo run -- -vv

# Logs show detailed traces
# User reports bug, asks them to share ~/.local/share/cyterm/cyterm.log
```

### Example 3: Performance Testing

```bash
# High framerate for smooth UI
cargo run -- --frame-rate 120 --tick-rate 10
```

### Example 4: Quiet Mode

```bash
# Minimal logging for production
cargo run -- -q

# Only warnings and errors logged
```

### Example 5: Environment Variable Override

```bash
# Set log level via environment
export RUST_LOG=debug
cargo run

# Or use project-specific env var
export CYTERM_LOG_LEVEL=trace
cargo run
```

---

## ROLLBACK PLAN

If anything breaks:

```bash
# Revert all changes
git checkout HEAD -- src/cli.rs src/logging.rs src/main.rs src/app/mod.rs src/config.rs

# Or delete new files and restore old main.rs
rm src/cli.rs src/logging.rs
git checkout HEAD -- src/main.rs src/app/mod.rs

# Rebuild
cargo clean
cargo build
```

**Before starting migration:**
```bash
# Create backup branch
git checkout -b backup-pre-migrate-6
git add -A
git commit -m "Backup before MIGRATE_6"
git checkout main
```

---

## REFERENCES

### Source Files (in this repo)

- [`src/main.rs`](../src/main.rs) - Current implementation (245 lines, 8x eprintln!)
- [`src/app/mod.rs:86,253`](../src/app/mod.rs#L86) - More eprintln! to replace
- [`src/executor/job_runner.rs:12`](../src/executor/job_runner.rs#L12) - Already uses tracing!
- [`src/executor/terminal.rs:14`](../src/executor/terminal.rs#L14) - Already uses tracing!
- [`src3/cli.rs`](../src3/cli.rs) - Target CLI implementation (16 lines)
- [`src3/logging.rs`](../src3/logging.rs) - Target logging implementation (36 lines)
- [`src3/config.rs:97-121`](../src3/config.rs#L97-L121) - Helper functions

### Key Code Locations

**eprintln! locations to replace:**
- [`src/main.rs:98`](../src/main.rs#L98) - Save history warning
- [`src/main.rs:121`](../src/main.rs#L121) - UI render error
- [`src/main.rs:152`](../src/main.rs#L152) - Event poll warning
- [`src/main.rs:211`](../src/main.rs#L211) - Save history warning
- [`src/main.rs:226`](../src/main.rs#L226) - Send command error
- [`src/main.rs:239`](../src/main.rs#L239) - Read event warning
- [`src/app/mod.rs:86`](../src/app/mod.rs#L86) - Load history note
- [`src/app/mod.rs:253`](../src/app/mod.rs#L253) - Save history warning

**Existing tracing usage (already works after init!):**
- [`src/executor/job_runner.rs`](../src/executor/job_runner.rs) - Uses debug, error, info, warn
- [`src/executor/terminal.rs`](../src/executor/terminal.rs) - Uses error

### External Documentation

- [clap derive documentation](https://docs.rs/clap/latest/clap/_derive/index.html)
- [tracing documentation](https://docs.rs/tracing/latest/tracing/)
- [tracing-subscriber documentation](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/)
- [directories crate](https://docs.rs/directories/latest/directories/)

---

## QUESTIONS & CLARIFICATIONS

### Q: Why not use stdout for logs?

**A:** TUI applications own the terminal. Logging to stdout/stderr breaks the UI. File-based logging keeps logs separate from the visual interface.

### Q: Why both verbose and quiet flags?

**A:** Different use cases:
- `-v` for debugging (show DEBUG messages)
- `-vv` for deep debugging (show TRACE messages)
- `-q` for production (only WARN/ERROR)
- Default (INFO) balances visibility and noise

### Q: What's the difference between RUST_LOG and CYTERM_LOG_LEVEL?

**A:**
- `RUST_LOG` is Rust's standard env var for all crates
- `CYTERM_LOG_LEVEL` is project-specific, only affects cyterm
- CLI flags override both

### Q: Where do logs go?

**A:** Platform-dependent via `directories` crate:
- **Linux:** `~/.local/share/cyterm/cyterm.log`
- **macOS:** `~/Library/Application Support/cyterm/cyterm.log`
- **Windows:** `C:\Users\<user>\AppData\Local\cyterm\cyterm.log`
- **Fallback:** `./.data/cyterm.log`

Can override with `CYTERM_DATA` env var.

### Q: Do we lose any functionality?

**A:** No! All existing functionality preserved:
- `--command` flag still works (moved to `cli::Cli`)
- Error messages still logged (just to file instead of stderr)
- All warnings/errors still visible (via tracing)
- Plus: Better debugging, persistent logs, verbosity control

### Q: What about release builds?

**A:** Tracing has minimal overhead:
- Disabled log levels compile to no-ops
- File I/O is buffered
- Zero-cost for disabled traces
- Can set default level to WARN in release

### Q: Can users disable logging?

**A:** Yes, several ways:
- `export RUST_LOG=off` before running
- `export CYTERM_LOG_LEVEL=off`
- Or modify code to check a flag

---

**Task File Updated**: 2025-10-11
**Updated By**: Claude (sequential_thinking analysis)
**Priority**: HIGH - Improves debugging and user experience
**Estimated Effort**: 1-2 hours (mostly search-and-replace)
