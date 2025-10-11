# MIGRATE_4: Event-Driven TUI Architecture Migration

## STATUS: Ready for Implementation
## DEPENDS ON: MIGRATE_1, MIGRATE_2 complete

---

## CORE OBJECTIVE

**Transform the monolithic event-driven architecture in `src/main.rs` (245 lines) into a clean, separated TUI abstraction using the proven pattern from `src3/tui.rs` (231 lines).**

### Why This Matters

The current `src/main.rs` tightly couples:
- Terminal setup/teardown (`enable_raw_mode`, `EnterAlternateScreen`, etc.)
- Event polling (`crossterm::event::poll`, `crossterm::event::read`)
- Drawing coordination (`terminal.draw`)
- Application logic (job updates, history updates)
- Error handling and cleanup

This creates a maintenance nightmare and prevents clean async handling. The `src3/` architecture elegantly separates these concerns with a dedicated `Tui` struct that handles all terminal I/O via channels.

### Key Architectural Insight

**The Pattern: Hide Async Complexity Behind Channels**

Following CLAUDE.md conventions:
- ❌ **Current**: Direct `crossterm::event::read()` blocks the main loop
- ✅ **Target**: `Tui` spawns async task, sends `Event` via channel
- ✅ **App**: Receives events from channel with clean `.next_event().await`

This follows the "Hidden Box/Pin" convention: synchronous interface, async implementation hidden.

---

## SOURCE CODE ANALYSIS

### Current Architecture (`src/main.rs:109-245`)

The `run_app` function is a 136-line monolith handling:

```rust
async fn run_app<B: Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
    mut job_rx: tokio_mpsc::UnboundedReceiver<CommandOutput>,
    job_runner: JobRunner,
    session_id: String,
) -> color_eyre::Result<()> {
    loop {
        // 1. DRAW (lines 118-124)
        terminal.draw(|f| { ui::ui(f, app) })?;

        // 2. JOB UPDATES (lines 127-142)
        if let Ok(event) = job_rx.try_recv() { /* handle */ }

        // 3. ANIMATION TIMING (line 145)
        app.last_frame_time = Instant::now();

        // 4. EVENT POLLING (lines 148-155)
        let poll_result = crossterm::event::poll(Duration::from_millis(50))?;

        // 5. EVENT HANDLING (lines 157-243)
        if poll_result {
            match event::read()? {
                Event::Key(key) => { /* 80+ lines of key handling */ }
                _ => {}
            }
        }
    }
}
```

**Problems:**
- No separation of frame rate (rendering) vs tick rate (logic updates)
- Event polling blocks, animation timing is hacky (`last_frame_time`)
- All key handling inline (80+ lines in match statement)
- No clean way to add mouse/paste support
- Terminal lifecycle mixed with application logic

### Target Architecture (`src3/tui.rs` + `src3/app.rs:100-134`)

**Clean Separation:**

#### 1. TUI Module (`src3/tui.rs:55-208`)
```rust
pub struct Tui {
    pub terminal: ratatui::Terminal<Backend<Stdout>>,
    pub task: JoinHandle<()>,              // Async event loop
    pub cancellation_token: CancellationToken,
    pub event_rx: UnboundedReceiver<Event>, // App receives from here
    pub event_tx: UnboundedSender<Event>,   // Internal sends here
    pub frame_rate: f64,                    // Rendering: 60 FPS
    pub tick_rate: f64,                     // Logic: 4 Hz
    pub mouse: bool,
    pub paste: bool,
}
```

#### 2. Event Enum (`src3/tui.rs:27-41`)
```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Event {
    Init,           // Sent once on startup
    Quit,           // Clean shutdown
    Error,          // Error state
    Closed,         // Channel closed
    Tick,           // Logic update (4 Hz)
    Render,         // Draw frame (60 Hz)
    FocusGained,    // Terminal focus
    FocusLost,      // Terminal blur
    Paste(String),  // Bracketed paste
    Key(KeyEvent),  // Keyboard input
    Mouse(MouseEvent), // Mouse input
    Resize(u16, u16),  // Terminal resize
}
```

#### 3. Event Loop (`src3/tui.rs:97-142`)

**Key Innovation: `tokio::select!` for concurrent event sources**

```rust
async fn event_loop(
    event_tx: UnboundedSender<Event>,
    cancellation_token: CancellationToken,
    tick_rate: f64,
    frame_rate: f64,
) -> Result<()> {
    let mut tick_interval = interval(Duration::from_secs_f64(1.0 / tick_rate));
    let mut render_interval = interval(Duration::from_secs_f64(1.0 / frame_rate));

    event_tx.send(Event::Init).expect("failed to send init event");

    loop {
        let event = tokio::select! {
            _ = cancellation_token.cancelled() => break,
            _ = tick_interval.tick() => Event::Tick,       // 4 Hz
            _ = render_interval.tick() => Event::Render,   // 60 Hz
            _ = tokio::time::sleep(Duration::from_millis(10)) => {
                if event::poll(Duration::from_millis(0))? {
                    match event::read()? {
                        CrosstermEvent::Key(key) if key.kind == KeyEventKind::Press => Event::Key(key),
                        CrosstermEvent::Mouse(mouse) => Event::Mouse(mouse),
                        CrosstermEvent::Resize(x, y) => Event::Resize(x, y),
                        CrosstermEvent::FocusLost => Event::FocusLost,
                        CrosstermEvent::FocusGained => Event::FocusGained,
                        CrosstermEvent::Paste(s) => Event::Paste(s),
                        _ => continue,
                    }
                } else {
                    continue;
                }
            },
        };
        if event_tx.send(event).is_err() { break; }
    }
    Ok(())
}
```

**Why This Works:**
- Separate intervals for rendering (60 Hz) and logic (4 Hz)
- Non-blocking event polling (Duration::from_millis(0))
- Clean cancellation via token
- All events channeled to app

#### 4. App Integration (`src3/app.rs:100-134`)

**Ultra-Clean Main Loop:**

```rust
pub async fn run(&mut self) -> Result<()> {
    let mut tui = Tui::new()?
        .tick_rate(self.tick_rate)
        .frame_rate(self.frame_rate);
    tui.enter()?;

    // Register component handlers (lines 107-115)
    for component in self.components.iter_mut() {
        component.register_action_handler(self.action_tx.clone())?;
        component.register_config_handler(self.config.clone())?;
        component.init(tui.size()?)?;
    }

    loop {
        self.handle_events(&mut tui).await?;  // Process TUI events
        self.handle_actions(&mut tui)?;        // Process actions

        if self.should_suspend {
            tui.suspend()?;
            // ... suspension logic ...
            tui.enter()?;
        } else if self.should_quit {
            tui.stop()?;
            break;
        }
    }

    tui.exit()?;
    Ok(())
}
```

**Compare to current 245-line main.rs!**

---

## DETAILED IMPLEMENTATION PLAN

### Phase 1: Create TUI Module

**File**: `src/tui.rs` (copy from `src3/tui.rs`)

**Key Structures:**

1. **Imports** (lines 1-26):
```rust
use std::{io::{stdout, Stdout}, ops::{Deref, DerefMut}, time::Duration};
use color_eyre::Result;
use crossterm::{
    cursor,
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste,
        EnableMouseCapture, Event as CrosstermEvent, KeyEvent, KeyEventKind, MouseEvent,
    },
    terminal::{EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::backend::CrosstermBackend as Backend;
use serde::{Deserialize, Serialize};
use tokio::{
    sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
    task::JoinHandle,
    time::interval,
};
use tokio_util::sync::CancellationToken;
use tracing::error;
```

**Dependencies Already Present:**
- ✅ `tokio = { version = "1.44.2", features = ["full"] }` (Cargo.toml:24)
- ✅ `tokio-util = "0.7.14"` (Cargo.toml:25)
- ✅ `crossterm = { version = "0.29.0", features = ["event-stream"] }` (Cargo.toml:13)
- ✅ `serde = { version = "1.0.219", features = ["derive"] }` (Cargo.toml:31)
- ✅ `tracing = "0.1.41"` (Cargo.toml:27)

**No new dependencies needed!**

2. **Event Enum** (copy lines 27-41 from src3/tui.rs)

3. **Tui Struct** (copy lines 43-53 from src3/tui.rs)

4. **Implementation Methods**:
   - `new()` - Initialize with channel (lines 56-69)
   - `tick_rate()` - Builder pattern (lines 71-74)
   - `frame_rate()` - Builder pattern (lines 76-79)
   - `start()` - Launch async event loop (lines 81-95)
   - `event_loop()` - Core async logic (lines 97-142)
   - `stop()` - Graceful shutdown (lines 144-159)
   - `enter()` - Setup terminal (lines 161-176)
   - `exit()` - Cleanup terminal (lines 178-192)
   - `cancel()` - Cancel token (lines 194-196)
   - `suspend()` - Suspend support (lines 198-203)
   - `next_event()` - Receive event (lines 205-207)

5. **Deref Traits** (lines 210-222) - Allow direct terminal access

6. **Drop Implementation** (lines 224-230) - Ensure cleanup

**Add to `src/main.rs`:**
```rust
mod tui;  // Add after line 8
```

### Phase 2: Update Action Enum

**File**: `src/action.rs`

**Current Issues:**
- Already has `InsertChar`, `InsertNewline` (lines 18-19)
- Already has `PageUp`, `PageDown` (lines 44-45)
- ✅ No changes needed!

**Verification:**
```bash
grep -E "InsertChar|InsertNewline|PageUp|PageDown" src/action.rs
# Should show all 4 actions present
```

### Phase 3: Transform Main Function

**File**: `src/main.rs`

**Current Structure** (lines 56-106):
```rust
#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    setup()?;
    let args = Args::parse();

    // Terminal setup (lines 62-66)
    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    // App setup (lines 68-86)
    let config = Config::default();
    let mut app = App::new(config);
    let (job_runner, job_rx) = JobRunner::new();
    let session_id = job_runner.create_session("default".to_string()).await?;
    if let Some(cmd) = args.command {
        job_runner.send_to_session(&session_id, cmd).await.ok();
    }

    // Run app (line 88)
    let res = run_app(&mut terminal, &mut app, job_rx, job_runner, session_id).await;

    // Cleanup (lines 91-99)
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    app.save_history()?;

    res
}
```

**Target Structure** (modeled on `src3/main.rs:20-29`):
```rust
#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    setup()?;
    let args = Args::parse();

    // Create app with rates from args
    let mut app = App::new_with_rates(args.tick_rate, args.frame_rate)?;

    // Run (everything happens in app.run())
    app.run().await?;

    Ok(())
}
```

**Changes Required:**
1. Delete terminal setup (lines 62-66) - moved to `Tui::enter()`
2. Delete cleanup (lines 91-99) - moved to `Tui::exit()`
3. Delete `run_app` function entirely (lines 109-245)
4. Update `Args` struct to include tick_rate/frame_rate

**Update Args** (lines 30-36):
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

### Phase 4: Transform App Module

**File**: `src/app/mod.rs`

**Add Fields** (lines 19-37):
```rust
pub struct App {
    // NEW: TUI configuration
    pub tick_rate: f64,
    pub frame_rate: f64,
    pub should_quit: bool,
    pub should_suspend: bool,

    // Component system
    components: HashMap<String, Box<dyn Component>>,
    action_tx: Option<UnboundedSender<Action>>,
    action_rx: Option<UnboundedReceiver<Action>>,

    // Existing fields...
    pub cursor_editor: CursorEditor,
    pub command_history: CommandHistory,
    pub entries: Vec<HistoryEntry>,
    // ... rest unchanged
}
```

**Update Constructor** (lines 44-90):
```rust
impl App {
    pub fn new_with_rates(tick_rate: f64, frame_rate: f64) -> color_eyre::Result<Self> {
        let config = Config::default();
        let mut app = Self::new(config);
        app.tick_rate = tick_rate;
        app.frame_rate = frame_rate;
        app.should_quit = false;
        app.should_suspend = false;
        Ok(app)
    }

    pub fn new(config: Config) -> Self {
        // ... existing code, add:
        Self {
            tick_rate: 4.0,
            frame_rate: 60.0,
            should_quit: false,
            should_suspend: false,
            // ... rest of existing fields
        }
    }
}
```

**Add Event Loop Method** (modeled on `src3/app.rs:100-134`):
```rust
impl App {
    pub async fn run(&mut self) -> color_eyre::Result<()> {
        use crate::tui::{Tui, Event};

        // Create TUI
        let mut tui = Tui::new()?
            .tick_rate(self.tick_rate)
            .frame_rate(self.frame_rate);
        tui.enter()?;

        // Initialize components
        for component in self.components.values_mut() {
            component.init(tui.size()?)?;
        }

        // Create JobRunner (moved from main)
        let (job_runner, mut job_rx) = JobRunner::new();
        let session_id = job_runner
            .create_session("default".to_string())
            .await?;

        // Main event loop
        loop {
            // 1. Handle TUI events
            if let Some(event) = tui.next_event().await {
                self.handle_tui_event(event)?;
            }

            // 2. Handle job updates
            if let Ok(job_event) = job_rx.try_recv() {
                self.handle_job_event(job_event)?;
            }

            // 3. Handle actions
            while let Ok(action) = self.action_rx.as_mut().unwrap().try_recv() {
                self.handle_action(action)?;

                // Update components
                for component in self.components.values_mut() {
                    component.update(action.clone())?;
                }
            }

            // 4. Render on Event::Render
            // (handled in handle_tui_event)

            // 5. Check exit conditions
            if self.should_quit {
                break;
            }
        }

        // Cleanup
        self.save_history()?;
        tui.exit()?;
        Ok(())
    }

    fn handle_tui_event(&mut self, event: Event) -> color_eyre::Result<()> {
        match event {
            Event::Quit => self.should_quit = true,
            Event::Tick => {
                // Logic updates (4 Hz)
                self.tick()?;
            }
            Event::Render => {
                // Rendering happens here (60 Hz)
                // Draw via tui is handled in loop
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                self.handle_key_event(key)?;
            }
            Event::Resize(w, h) => {
                self.handle_resize(w, h)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_key_event(&mut self, key: KeyEvent) -> color_eyre::Result<()> {
        // Extract from current main.rs:160-235
        let action = match key.code {
            KeyCode::Char('q') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                Some(Action::Quit)
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                Some(Action::Quit)
            }
            KeyCode::Char('\n') => Some(Action::InsertNewline),
            KeyCode::Char(c) => Some(Action::InsertChar(c)),
            KeyCode::Backspace => Some(Action::Backspace),
            KeyCode::Delete => Some(Action::Delete),
            KeyCode::Left => Some(Action::CursorLeft),
            KeyCode::Right => Some(Action::CursorRight),
            KeyCode::Up => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Some(Action::ScrollUp)
                } else {
                    Some(Action::HistoryPrev)
                }
            }
            KeyCode::Down => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    Some(Action::ScrollDown)
                } else {
                    Some(Action::HistoryNext)
                }
            }
            KeyCode::PageUp => Some(Action::PageUp),
            KeyCode::PageDown => Some(Action::PageDown),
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
            KeyCode::Enter => {
                if key.modifiers.contains(KeyModifiers::SHIFT) {
                    Some(Action::InsertNewline)
                } else {
                    Some(Action::ExecuteCommand)
                }
            }
            _ => None,
        };

        if let Some(action) = action {
            if let Some(tx) = &self.action_tx {
                tx.send(action)?;
            }
        }

        Ok(())
    }

    fn tick(&mut self) -> color_eyre::Result<()> {
        // Logic updates that should happen at tick rate
        // Currently animation timing, could add other periodic tasks
        self.last_frame_time = Instant::now();
        Ok(())
    }

    fn handle_resize(&mut self, _w: u16, _h: u16) -> color_eyre::Result<()> {
        // Handle terminal resize
        Ok(())
    }

    fn handle_job_event(&mut self, event: CommandOutput) -> color_eyre::Result<()> {
        // Extract from current main.rs:128-142
        match event {
            CommandOutput::Started(job_info) => {
                self.handle_job_started(job_info);
            }
            CommandOutput::Output { id, screen } => {
                self.handle_job_output(&id, screen);
            }
            CommandOutput::Completed { id, success } => {
                self.handle_job_completed(&id, success);
            }
            CommandOutput::Cancelled(id) => {
                self.handle_job_cancelled(&id);
            }
        }
        Ok(())
    }
}
```

### Phase 5: Update UI Drawing

**File**: `src/ui/mod.rs` (lines 11-14)

**Current:**
```rust
pub fn ui(f: &mut ratatui::Frame<'_>, app: &mut App) -> color_eyre::Result<()> {
    app.draw(f)
}
```

**This is fine! Drawing happens in App::draw(), called from event loop.**

However, need to integrate drawing into the run loop:

```rust
// In App::run(), after handling events:
if matches!(last_event, Some(Event::Render)) {
    tui.draw(|f| {
        if let Err(e) = self.draw(f) {
            eprintln!("Draw error: {}", e);
        }
    })?;
}
```

### Phase 6: Setup Modules (Optional Enhancements)

**These are in src3/ but not critical for MIGRATE_4:**

#### Optional: Add CLI Module (`src/cli.rs`)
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

    /// Optional command to run immediately
    #[arg(short, long)]
    pub command: Option<String>,
}
```

**Could replace inline Args struct in main.rs if desired.**

#### Optional: Add Logging Module (`src/logging.rs`)

Copy from `src3/logging.rs` if structured logging to file is desired. Current setup() in main.rs (lines 39-52) uses color_eyre which is sufficient.

#### Optional: Add Errors Module (`src/errors.rs`)

Copy from `src3/errors.rs` for enhanced panic handling with TUI cleanup. Current panic hook in setup() (lines 44-50) is basic but functional.

**Decision: Skip these for MIGRATE_4. Add in MIGRATE_5 if needed.**

---

## IMPLEMENTATION SEQUENCE

### Step 1: Add TUI Module (15 min)
```bash
# Copy and adapt
cp src3/tui.rs src/tui.rs

# Add to main.rs after line 8
echo "mod tui;" >> src/main.rs

# Compile check
cargo check --message-format short --quiet
```

### Step 2: Update App Structure (20 min)

Edit `src/app/mod.rs`:
1. Add `tick_rate`, `frame_rate`, `should_quit`, `should_suspend` fields
2. Add `new_with_rates()` constructor
3. Update `new()` to initialize new fields

```bash
cargo check --message-format short --quiet
```

### Step 3: Add App::run() Method (45 min)

Add to `src/app/mod.rs`:
1. Add `run()` method (main event loop)
2. Add `handle_tui_event()` method
3. Add `handle_key_event()` method (extract from main.rs:160-235)
4. Add `handle_job_event()` method (extract from main.rs:128-142)
5. Add `tick()` method
6. Add `handle_resize()` method

```bash
cargo check --message-format short --quiet
```

### Step 4: Simplify Main (10 min)

Edit `src/main.rs`:
1. Update `Args` struct (add tick_rate, frame_rate)
2. Replace main() body (lines 56-106) with:
   ```rust
   setup()?;
   let args = Args::parse();
   let mut app = App::new_with_rates(args.tick_rate, args.frame_rate)?;
   app.run().await?;
   Ok(())
   ```
3. Delete `run_app()` function (lines 109-245)

```bash
cargo check --message-format short --quiet
```

### Step 5: Integration Testing (30 min)

```bash
# Build
cargo build

# Run
cargo run

# Test with command
cargo run -- --command "echo hello"

# Test with custom rates
cargo run -- --tick-rate 2.0 --frame-rate 30.0

# Verify features work:
# - Keyboard input
# - Command execution
# - Job tracking
# - Scrolling
# - History (up/down arrows)
# - Quit (Ctrl-C, Ctrl-Q)
```

### Step 6: Verify Zero Duplication

```bash
# These should all return ZERO matches:
grep -r "crossterm::event::read()" src/main.rs
grep -r "enable_raw_mode()" src/main.rs
grep -r "EnterAlternateScreen" src/main.rs

# Main should be under 100 lines:
wc -l src/main.rs

# TUI module should exist:
ls -l src/tui.rs

# App should have run method:
grep "pub async fn run" src/app/mod.rs
```

---

## KEY PATTERNS TO FOLLOW

### Pattern 1: Channel-Based Event Handling

**Bad (current):**
```rust
loop {
    if crossterm::event::poll(Duration::from_millis(50))? {
        match crossterm::event::read()? {
            // Handle inline
        }
    }
}
```

**Good (target):**
```rust
// TUI spawns task:
tokio::spawn(async move {
    loop {
        tokio::select! {
            _ = tick_interval.tick() => event_tx.send(Event::Tick)?,
            _ = render_interval.tick() => event_tx.send(Event::Render)?,
            // ... crossterm events ...
        }
    }
});

// App receives:
loop {
    if let Some(event) = tui.next_event().await {
        self.handle_event(event)?;
    }
}
```

### Pattern 2: Separate Rates

**Tick Rate (4 Hz)** - Logic updates:
- Check for job completion
- Update animations
- Periodic state checks

**Frame Rate (60 Hz)** - Visual updates:
- Redraw terminal
- Smooth scrolling
- Cursor blinking

```rust
match event {
    Event::Tick => self.update_logic(),
    Event::Render => tui.draw(|f| self.draw(f))?,
    // ...
}
```

### Pattern 3: Builder Pattern for TUI

```rust
let mut tui = Tui::new()?
    .tick_rate(4.0)
    .frame_rate(60.0);
    // .mouse(true)    // Could enable later
    // .paste(true)    // Could enable later
```

### Pattern 4: Deref for Terminal Access

```rust
impl Deref for Tui {
    type Target = ratatui::Terminal<Backend<Stdout>>;
    fn deref(&self) -> &Self::Target { &self.terminal }
}

// Allows:
tui.draw(|f| { ... })?;  // Direct terminal method
tui.size()?;              // Direct terminal method
```

---

## CRITICAL MIGRATION NOTES

### What Gets Moved Where

**FROM main.rs → TO Tui::enter():**
- `enable_raw_mode()`
- `EnterAlternateScreen`
- `cursor::Hide`
- Mouse/paste setup (if enabled)

**FROM main.rs → TO Tui::exit():**
- `disable_raw_mode()`
- `LeaveAlternateScreen`
- `cursor::Show`
- Mouse/paste cleanup

**FROM main.rs → TO Tui::start() (async task):**
- `crossterm::event::poll()`
- `crossterm::event::read()`
- Event type conversion
- Tick/render timing

**FROM main.rs run_app() → TO App::run():**
- Event loop structure
- Job update handling (lines 127-142)
- Key event handling (lines 160-235)
- Drawing coordination (lines 118-124)

**STAYS in main.rs (minimal setup):**
- Color eyre setup
- Panic hook
- Args parsing
- Call to `app.run().await`

### Common Pitfalls

1. **Forgetting to call `tui.enter()`** → Terminal stays in normal mode
2. **Not calling `tui.exit()` on error** → Terminal left in raw mode
3. **Sending too many Render events** → Performance issues
4. **Blocking in event handler** → Unresponsive UI
5. **Not draining action_rx** → Memory leak

### Compatibility Notes

**Crossterm Version:**
- Current: `crossterm = "0.29.0"` with `event-stream` feature ✅
- Needed for `EventStream::new()` (alternative to direct polling)
- Our impl uses direct `event::read()` which is fine

**Tokio Version:**
- Current: `tokio = "1.44.2"` with `full` features ✅
- Includes `sync`, `time`, `macros` - all needed

**Ratatui:**
- Current: `ratatui = "0.30.0-alpha.5"` ✅
- Compatible with Backend pattern

---

## EXPECTED RESULTS

### Before Migration

**File Sizes:**
- `src/main.rs`: 245 lines (monolithic)
- `src/app/mod.rs`: 527 lines (state management only)
- No `src/tui.rs`

**Architecture:**
```
main.rs
├── Terminal setup
├── Event polling
├── Key handling (80+ lines inline)
├── Job updates
├── Drawing
└── Cleanup
```

### After Migration

**File Sizes:**
- `src/main.rs`: ~60 lines (setup + args + call run)
- `src/app/mod.rs`: ~700 lines (state + event loop)
- `src/tui.rs`: 231 lines (terminal abstraction)

**Architecture:**
```
main.rs (60 lines)
└── App::run()
    ├── Tui::new() → spawns event task
    ├── Event loop
    │   ├── tui.next_event() → receives from channel
    │   ├── handle_tui_event()
    │   ├── handle_job_event()
    │   └── handle_actions()
    └── tui.exit()

Tui (separate module, 231 lines)
├── Async event task
│   ├── Tick interval (4 Hz)
│   ├── Render interval (60 Hz)
│   └── Crossterm events
├── Terminal lifecycle
└── Channel communication
```

### Performance Improvements

**Before:**
- Mixed frame/tick rates (hardcoded 50ms poll)
- Blocking event reads
- Animation timing hacks (`last_frame_time`)

**After:**
- Independent tick (4 Hz) and render (60 Hz) rates
- Non-blocking async event handling
- Smooth animations via proper timing

### Maintainability Improvements

**Before:**
- 136-line `run_app()` function
- All concerns mixed
- Hard to add features (mouse, paste, etc.)

**After:**
- Separated concerns (TUI vs App vs Main)
- Easy to add features (just add Event variant)
- Testable components

---

## DEFINITION OF DONE

### Code Metrics

```bash
# Main should be minimal
test $(wc -l < src/main.rs) -lt 100

# No terminal setup in main
! grep -q "enable_raw_mode" src/main.rs
! grep -q "EnterAlternateScreen" src/main.rs

# TUI module exists and is complete
test -f src/tui.rs
grep -q "pub struct Tui" src/tui.rs
grep -q "pub enum Event" src/tui.rs
grep -q "async fn event_loop" src/tui.rs

# App has event loop
grep -q "pub async fn run" src/app/mod.rs
grep -q "next_event" src/app/mod.rs
```

### Functional Tests

- [ ] Application starts without errors
- [ ] Command input works (typing, cursor movement)
- [ ] Commands execute and show output
- [ ] Job tracking displays correctly
- [ ] History navigation works (up/down arrows)
- [ ] Scrolling works (Ctrl-Up/Down, PageUp/Down)
- [ ] Application quits cleanly (Ctrl-C, Ctrl-Q)
- [ ] Terminal restored correctly on exit
- [ ] Terminal restored correctly on panic
- [ ] FPS counter shows ~60 FPS (if enabled)

### Architecture Validation

- [ ] Zero direct `crossterm::event::read()` in main.rs
- [ ] Zero direct `terminal.draw()` in main.rs
- [ ] All terminal lifecycle in `Tui` methods
- [ ] Event handling via `Event` enum
- [ ] Separate tick/render rates functional
- [ ] Clean separation: Main → App → Tui

---

## ROLLBACK PLAN

If the migration fails:

```bash
# Restore old main.rs
git checkout HEAD -- src/main.rs src/app/mod.rs

# Remove new TUI module
rm src/tui.rs

# Rebuild
cargo clean
cargo build
```

**Before starting migration:**
```bash
# Create backup branch
git checkout -b backup-pre-migrate-4
git add -A
git commit -m "Backup before MIGRATE_4"
git checkout main
```

---

## REFERENCES

### Source Files (in this repo)

- [`src3/tui.rs`](../src3/tui.rs) - Target TUI implementation (231 lines)
- [`src3/main.rs`](../src3/main.rs) - Target main structure (30 lines)
- [`src3/app.rs`](../src3/app.rs) - Target App::run() pattern (100-134)
- [`src/main.rs`](../src/main.rs) - Current monolithic implementation (245 lines)
- [`src/app/mod.rs`](../src/app/mod.rs) - Current App state management (527 lines)

### Key Code Patterns

**Current event handling** - [`src/main.rs:148-243`](../src/main.rs#L148-L243)
**Target event loop** - [`src3/tui.rs:97-142`](../src3/tui.rs#L97-L142)
**Target app loop** - [`src3/app.rs:100-134`](../src3/app.rs#L100-L134)

### External Documentation

- [Ratatui async example](https://github.com/ratatui-org/ratatui/tree/main/examples/async.rs)
- [Crossterm event handling](https://docs.rs/crossterm/latest/crossterm/event/index.html)
- [Tokio select!](https://docs.rs/tokio/latest/tokio/macro.select.html)
- [Tokio cancellation](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html)

---

## QUESTIONS & CLARIFICATIONS

### Q: Why separate tick and frame rates?

**A:** Different concerns:
- **Tick (4 Hz)**: Logic updates, don't need to run every frame
- **Render (60 Hz)**: Smooth visual updates for animations, scrolling, etc.

Without separation, either logic runs too often (wasted CPU) or rendering too slow (janky UI).

### Q: Why use channels instead of direct async?

**A:** Follows CLAUDE.md "Hidden Box/Pin" pattern:
- Hides async complexity from App
- Clean cancellation via token
- Easy to test (mock events)
- No lifetime issues with futures

### Q: Can we enable mouse/paste support?

**A:** Yes! Already supported in Tui struct:
```rust
let mut tui = Tui::new()?
    .tick_rate(4.0)
    .frame_rate(60.0)
    .mouse(true)    // Enable mouse
    .paste(true);   // Enable bracketed paste
```

Just need to handle `Event::Mouse` and `Event::Paste` in `handle_tui_event()`.

### Q: What about config file integration?

**A:** Current `Config` in src/ is simple (src/config.rs:8-108). src3/ has advanced config with keybindings and styles (src3/config.rs:16-540). That's a separate migration (MIGRATE_6?). For MIGRATE_4, keep current Config and just pass rates via CLI args.

### Q: Where does JobRunner initialization go?

**A:** Move into `App::run()` since it's application-level concern, not main concern. See implementation in Phase 4 above.

---

**Task File Updated**: 2025-10-11
**Updated By**: Claude (sequential_thinking analysis)
**Priority**: HIGH - Unblocks clean async handling and component system
**Estimated Effort**: 2-3 hours (implementation + testing)
