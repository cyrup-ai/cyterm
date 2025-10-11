# MIGRATE_3: Advanced Configuration System Migration

## STATUS: Ready for Implementation
## DEPENDS ON: MIGRATE_2 complete

---

## CORE OBJECTIVE

Replace simple hardcoded Config struct with advanced file-based configuration system from src3/. This enables user customization of keybindings, colors, themes, and application behavior.

**CRITICAL**: Complete replacement. Delete ALL hardcoded config code. Zero duplication.

---

## STRATEGIC ANALYSIS

### What Already Exists

After examining the codebase, here's what we have:

**Current `src/config.rs` (109 lines - SIMPLE):**
- ✅ Basic Config struct with hardcoded defaults
- ✅ Simple Mode-based style HashMap
- ✅ `get_style()` accessor method
- ❌ NO file-based configuration
- ❌ NO keybinding system
- ❌ NO XDG directory support
- ❌ NO environment variable overrides
- ❌ NO multi-format support (JSON5/YAML/TOML)

**Target `src3/config.rs` (540 lines - ADVANCED):**
- ✅ File-based configuration with multi-format support
- ✅ KeyBindings system with custom deserialization
- ✅ Styles system with string-based color parsing
- ✅ XDG directory support (config_dir, data_dir)
- ✅ Environment variable overrides
- ✅ Layered config (defaults + user overrides)
- ✅ parse_key_event() for flexible keybinding syntax
- ✅ parse_style() for human-readable color strings
- ✅ Comprehensive test coverage

**Existing `/.config/config.json5` (68 lines):**
- ✅ Keybindings for Home, Command, Jobs modes
- ✅ Styles for each mode
- ✅ Already structured correctly for src3/ config system

**Current Hardcoded Keybindings (`src/main.rs` lines 156-196):**
```rust
match key.code {
    KeyCode::Char('q') if key.modifiers.contains(CONTROL) => Action::Quit,
    KeyCode::Up => {
        if key.modifiers.contains(CONTROL) {
            Action::ScrollUp
        } else {
            Action::HistoryPrev
        }
    },
    // ... 40+ lines of hardcoded matches
}
```

**Current Hardcoded Styles (Multiple files):**
- `src/ui/tab_view.rs`: 15+ DraculaTheme usages
- `src/ui/unified_view.rs`: 10+ DraculaTheme usages
- `src/ui/command_input.rs`: 8+ DraculaTheme usages
- `src/highlighting/mod.rs`: 12+ DraculaTheme usages
- `src/ui/throbber.rs`: 1 DraculaTheme usage

**Dependencies Analysis:**
- ✅ `config = "0.15.11"` - ALREADY in Cargo.toml (latest is 0.15.18)
- ✅ `json5 = "0.4.1"` - ALREADY in Cargo.toml
- ✅ `serde = "1.0.219"` - ALREADY in Cargo.toml
- ✅ `directories = "6.0.0"` - ALREADY in Cargo.toml
- ✅ `derive_deref = "1.1.1"` - ALREADY in Cargo.toml (using 1.1.1)
- ✅ `lazy_static = "1.5.0"` - ALREADY in Cargo.toml
- ✅ ALL required dependencies already present!

**Mode Enum Differences:**

`src/app/types.rs`:
```rust
pub enum Mode {
    Normal,   // Extra
    Insert,   // Extra
    Home,
    Command,
    Jobs,
}
```

`src3/types.rs`:
```rust
pub enum Mode {
    #[default]
    Home,
    Command,
    Jobs,
}
```

**Decision:** Update src/ Mode to match src3/ (simpler, more focused)

---

## DETAILED MIGRATION STRATEGY

### Phase 1: Config System Foundation

#### Step 1.1: Update Mode Enum

**File:** `src/app/types.rs`

**Current:**
```rust
/// Component mode for UI styling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
```

**Replace with:**
```rust
use serde::{Deserialize, Serialize};

/// Component mode for UI styling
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
```

**What Changed:**
1. Removed `Normal` and `Insert` modes (not used in practice)
2. Added `Serialize`, `Deserialize` derives for config file support
3. Changed default from `Normal` to `Home`
4. Added `#[default]` attribute macro

**Impact:**
- Need to update any code referencing `Mode::Normal` or `Mode::Insert`
- Search: `grep -r "Mode::Normal\|Mode::Insert" src/`

---

#### Step 1.2: Replace Config Module

**File:** `src/config.rs`

**Action:** **COMPLETE REPLACEMENT** - Delete current 109 lines, replace with src3/config.rs (540 lines)

**What to Copy:**
```bash
cp src3/config.rs src/config.rs
```

**Key Components in New Config:**

1. **Config Struct:**
```rust
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub keybindings: KeyBindings,
    #[serde(default)]
    pub styles: Styles,
}
```

2. **Config Loading (Lines 36-94):**
```rust
impl Config {
    pub fn new() -> Result<Self, config::ConfigError> {
        // Load embedded default config from .config/config.json5
        let default_config: Config = json5::from_str(CONFIG)?;

        let data_dir = get_data_dir();
        let config_dir = get_config_dir();

        let mut builder = config::Config::builder()
            .set_default("data_dir", data_dir_str)?
            .set_default("config_dir", config_dir_str)?;

        // Try multiple file formats
        let config_files = [
            ("config.json5", config::FileFormat::Json5),
            ("config.json", config::FileFormat::Json),
            ("config.yaml", config::FileFormat::Yaml),
            ("config.toml", config::FileFormat::Toml),
            ("config.ini", config::FileFormat::Ini),
        ];

        for (file, format) in &config_files {
            builder = builder.add_source(
                config::File::from(config_dir.join(file))
                    .format(*format)
                    .required(false)
            );
        }

        let mut cfg: Self = builder.build()?.try_deserialize()?;

        // Merge defaults with user config
        for (mode, default_bindings) in default_config.keybindings.iter() {
            let user_bindings = cfg.keybindings.entry(*mode).or_default();
            for (key, cmd) in default_bindings.iter() {
                user_bindings.entry(key.clone()).or_insert_with(|| cmd.clone());
            }
        }

        for (mode, default_styles) in default_config.styles.iter() {
            let user_styles = cfg.styles.entry(*mode).or_default();
            for (style_key, style) in default_styles.iter() {
                user_styles.entry(style_key.clone()).or_insert(*style);
            }
        }

        Ok(cfg)
    }
}
```

3. **XDG Directory Support (Lines 97-121):**
```rust
pub fn get_data_dir() -> PathBuf {
    if let Some(s) = DATA_FOLDER.clone() {
        s
    } else if let Some(proj_dirs) = project_directory() {
        proj_dirs.data_local_dir().to_path_buf()
    } else {
        PathBuf::from(".").join(".data")
    }
}

pub fn get_config_dir() -> PathBuf {
    if let Some(s) = CONFIG_FOLDER.clone() {
        s
    } else if let Some(proj_dirs) = project_directory() {
        proj_dirs.config_local_dir().to_path_buf()
    } else {
        PathBuf::from(".").join(".config")
    }
}

fn project_directory() -> Option<ProjectDirs> {
    ProjectDirs::from("com", "kdheepak", env!("CARGO_PKG_NAME"))
}
```

4. **KeyBindings Type (Lines 123-152):**
```rust
#[derive(Clone, Debug, Default, Deref, DerefMut)]
pub struct KeyBindings(pub HashMap<Mode, HashMap<Vec<KeyEvent>, Action>>);

impl<'de> Deserialize<'de> for KeyBindings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let parsed_map = HashMap::<Mode, HashMap<String, Action>>::deserialize(deserializer)?;

        let keybindings = parsed_map
            .into_iter()
            .map(|(mode, inner_map)| {
                let converted_inner_map = inner_map
                    .into_iter()
                    .filter_map(|(key_str, cmd)| {
                        match parse_key_sequence(&key_str) {
                            Ok(key) => Some((key, cmd)),
                            Err(e) => {
                                error!("Failed to parse key sequence '{}': {}", key_str, e);
                                None
                            }
                        }
                    })
                    .collect();
                (mode, converted_inner_map)
            })
            .collect();

        Ok(KeyBindings(keybindings))
    }
}
```

5. **Key Event Parsing (Lines 154-260):**
```rust
fn parse_key_event(raw: &str) -> Result<KeyEvent, String> {
    let raw_lower = raw.to_ascii_lowercase();
    let (remaining, modifiers) = extract_modifiers(&raw_lower);
    parse_key_code_with_modifiers(remaining, modifiers)
}

fn extract_modifiers(raw: &str) -> (&str, KeyModifiers) {
    let mut modifiers = KeyModifiers::empty();
    let mut current = raw;

    loop {
        match current {
            rest if rest.starts_with("ctrl-") => {
                modifiers.insert(KeyModifiers::CONTROL);
                current = &rest[5..];
            }
            rest if rest.starts_with("alt-") => {
                modifiers.insert(KeyModifiers::ALT);
                current = &rest[4..];
            }
            rest if rest.starts_with("shift-") => {
                modifiers.insert(KeyModifiers::SHIFT);
                current = &rest[6..];
            }
            _ => break,
        };
    }

    (current, modifiers)
}

fn parse_key_code_with_modifiers(raw: &str, mut modifiers: KeyModifiers) -> Result<KeyEvent, String> {
    let c = match raw {
        "esc" => KeyCode::Esc,
        "enter" => KeyCode::Enter,
        "left" => KeyCode::Left,
        "right" => KeyCode::Right,
        "up" => KeyCode::Up,
        "down" => KeyCode::Down,
        "home" => KeyCode::Home,
        "end" => KeyCode::End,
        "pageup" => KeyCode::PageUp,
        "pagedown" => KeyCode::PageDown,
        "backtab" => {
            modifiers.insert(KeyModifiers::SHIFT);
            KeyCode::BackTab
        }
        "backspace" => KeyCode::Backspace,
        "delete" => KeyCode::Delete,
        "insert" => KeyCode::Insert,
        "f1" => KeyCode::F(1),
        // ... F2-F12
        "space" => KeyCode::Char(' '),
        "tab" => KeyCode::Tab,
        c if c.len() == 1 => {
            let mut c = c.chars().next().unwrap();
            if modifiers.contains(KeyModifiers::SHIFT) {
                c = c.to_ascii_uppercase();
            }
            KeyCode::Char(c)
        }
        _ => return Err(format!("Unable to parse {raw}")),
    };
    Ok(KeyEvent::new(c, modifiers))
}

pub fn parse_key_sequence(raw: &str) -> Result<Vec<KeyEvent>, String> {
    // Handles sequences like "<Ctrl-q>" or "<Ctrl-Up>"
    let raw = raw.strip_prefix('<').unwrap_or(raw);
    let raw = raw.strip_suffix('>').unwrap_or(raw);

    // For now, single key events (no chords)
    vec![parse_key_event(raw)].into_iter().collect()
}
```

6. **Styles Type (Lines 262-285):**
```rust
#[derive(Clone, Debug, Default, Deref, DerefMut)]
pub struct Styles(pub HashMap<Mode, HashMap<String, Style>>);

impl<'de> Deserialize<'de> for Styles {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let parsed_map = HashMap::<Mode, HashMap<String, String>>::deserialize(deserializer)?;

        let styles = parsed_map
            .into_iter()
            .map(|(mode, inner_map)| {
                let converted_inner_map = inner_map
                    .into_iter()
                    .map(|(str, style)| (str, parse_style(&style)))
                    .collect();
                (mode, converted_inner_map)
            })
            .collect();

        Ok(Styles(styles))
    }
}
```

7. **Style Parsing (Lines 287-389):**
```rust
pub fn parse_style(line: &str) -> Style {
    let (foreground, background) =
        line.split_at(line.to_lowercase().find("on ").unwrap_or(line.len()));
    let foreground = process_color_string(foreground);
    let background = process_color_string(&background.replace("on ", ""));

    let mut style = Style::default();
    if let Some(fg) = parse_color(&foreground.0) {
        style = style.fg(fg);
    }
    if let Some(bg) = parse_color(&background.0) {
        style = style.bg(bg);
    }
    style = style.add_modifier(foreground.1 | background.1);
    style
}

fn process_color_string(color_str: &str) -> (String, Modifier) {
    let color = color_str
        .replace("grey", "gray")
        .replace("bright ", "")
        .replace("bold ", "")
        .replace("underline ", "")
        .replace("inverse ", "");

    let mut modifiers = Modifier::empty();
    if color_str.contains("underline") {
        modifiers |= Modifier::UNDERLINED;
    }
    if color_str.contains("bold") {
        modifiers |= Modifier::BOLD;
    }
    if color_str.contains("inverse") {
        modifiers |= Modifier::REVERSED;
    }

    (color, modifiers)
}

fn parse_color(s: &str) -> Option<Color> {
    let s = s.trim();
    match s {
        "black" => Some(Color::Indexed(0)),
        "red" => Some(Color::Indexed(1)),
        "green" => Some(Color::Indexed(2)),
        "yellow" => Some(Color::Indexed(3)),
        "blue" => Some(Color::Indexed(4)),
        "magenta" => Some(Color::Indexed(5)),
        "cyan" => Some(Color::Indexed(6)),
        "white" => Some(Color::Indexed(7)),
        "bold black" => Some(Color::Indexed(8)),
        "bold red" => Some(Color::Indexed(9)),
        // ... more color mappings
        _ if s.starts_with("rgb") => {
            // Parse rgb### format
            let red = (s.as_bytes()[3] as char).to_digit(10).unwrap_or_default() as u8;
            let green = (s.as_bytes()[4] as char).to_digit(10).unwrap_or_default() as u8;
            let blue = (s.as_bytes()[5] as char).to_digit(10).unwrap_or_default() as u8;
            let c = 16 + red * 36 + green * 6 + blue;
            Some(Color::Indexed(c))
        }
        _ => None,
    }
}
```

**Important Notes:**
1. The src3/config.rs references `key_event_to_string` in tests but doesn't define it - this is a missing utility function that we should add or remove the test
2. The config system uses `const CONFIG: &str = include_str!("../.config/config.json5");` to embed the default config
3. Environment variables `CYRUN_CONFIG` and `CYRUN_DATA` can override directories

---

### Phase 2: Update Main.rs for Config-Driven Keybindings

#### Step 2.1: Update App Initialization

**File:** `src/main.rs`

**Current (Line 71):**
```rust
let config = Config::default();
let mut app = App::new(config);
```

**Replace with:**
```rust
let config = Config::new()
    .wrap_err("Failed to load configuration")?;
let mut app = App::new(config);
```

---

#### Step 2.2: Replace Hardcoded Keybinding Logic

**File:** `src/main.rs` (Lines 156-196)

**Current:**
```rust
let action = match key.code {
    KeyCode::Char('q') if key.modifiers.contains(event::KeyModifiers::CONTROL) => Some(Action::Quit),
    KeyCode::Char('c') if key.modifiers.contains(event::KeyModifiers::CONTROL) => Some(Action::Quit),
    KeyCode::Char('\n') => Some(Action::InsertNewline),
    KeyCode::Char(c) => Some(Action::InsertChar(c)),
    KeyCode::Backspace => Some(Action::Backspace),
    KeyCode::Delete => Some(Action::Delete),
    KeyCode::Left => Some(Action::CursorLeft),
    KeyCode::Right => Some(Action::CursorRight),
    KeyCode::Up => {
        if key.modifiers.contains(event::KeyModifiers::CONTROL) {
            Some(Action::ScrollUp)
        } else {
            Some(Action::HistoryPrev)
        }
    }
    KeyCode::Down => {
        if key.modifiers.contains(event::KeyModifiers::CONTROL) {
            Some(Action::ScrollDown)
        } else {
            Some(Action::HistoryNext)
        }
    }
    KeyCode::PageUp => Some(Action::PageUp),
    KeyCode::PageDown => Some(Action::PageDown),
    KeyCode::Tab => {
        if key.modifiers.contains(event::KeyModifiers::SHIFT)
            || app.command_input().starts_with('/')
            || app.command_input().starts_with(':')
        {
            Some(Action::CommandComplete)
        } else {
            Some(Action::ToggleTab)
        }
    }
    KeyCode::Enter => {
        if key.modifiers.contains(event::KeyModifiers::SHIFT) {
            Some(Action::InsertNewline)
        } else {
            Some(Action::ExecuteCommand)
        }
    }
    _ => None,
};
```

**Replace with:**
```rust
// Get current mode (for now, default to Command mode)
// TODO: Track mode in App state once MIGRATE_2 component system is complete
let current_mode = Mode::Command;

// Look up action from keybindings
let action = app.config.keybindings
    .get(&current_mode)
    .and_then(|bindings| {
        // Try to find exact match for this key event
        bindings.iter()
            .find(|(key_seq, _)| {
                key_seq.len() == 1 && key_seq[0] == key
            })
            .map(|(_, action)| action.clone())
    })
    // Fallback for character input (typing)
    .or_else(|| {
        match key.code {
            KeyCode::Char(c) if !key.modifiers.contains(event::KeyModifiers::CONTROL)
                            && !key.modifiers.contains(event::KeyModifiers::ALT) => {
                Some(Action::InsertChar(c))
            }
            _ => None,
        }
    });
```

**What Changed:**
1. **Config-driven lookup**: Check `app.config.keybindings` for key → action mapping
2. **Mode-aware**: Keybindings depend on current mode
3. **Fallback for typing**: Allow character input when no keybinding matches
4. **Removed hardcoding**: All keybindings come from config file

**Benefits:**
- Users can customize keybindings in `~/.config/cyrun/config.json5`
- No recompilation needed for keybinding changes
- Modal keybindings (different keys per mode)

---

### Phase 3: Update App for Config-Driven Styles

#### Step 3.1: Update App::new() Signature

**File:** `src/app/mod.rs`

**Current:**
```rust
impl App {
    pub fn new(config: Config) -> Self {
        // ...
    }
}
```

**Keep the same** - App already takes Config

**Update config initialization in App methods:**

**Current:**
```rust
// In src/app/mod.rs various methods
let running_style = app.config
    .get_style(Mode::Jobs, "job_running_fg")
    .unwrap_or_else(|| Style::default().fg(DraculaTheme::YELLOW));
```

**Replace with:**
```rust
// After MIGRATE_2 (component system), styles will be accessed via:
let running_style = self.config.styles
    .get(&Mode::Jobs)
    .and_then(|styles| styles.get("job_running_fg"))
    .copied()
    .unwrap_or_else(|| Style::default().fg(Color::Yellow));
```

**Note:** The `Config::get_style()` method doesn't exist in src3/config.rs, so we need to add it:

```rust
// Add to src/config.rs
impl Config {
    /// Get a style for a specific mode and style name
    pub fn get_style(&self, mode: Mode, style_name: &str) -> Option<Style> {
        self.styles
            .get(&mode)
            .and_then(|mode_styles| mode_styles.get(style_name))
            .copied()
    }

    /// Get a style with a fallback default
    pub fn get_style_or(&self, mode: Mode, style_name: &str, default: Style) -> Style {
        self.get_style(mode, style_name).unwrap_or(default)
    }
}
```

---

#### Step 3.2: Remove DraculaTheme Hardcoding

**Files to Update:**

1. **`src/ui/tab_view.rs`**
2. **`src/ui/unified_view.rs`**
3. **`src/ui/command_input.rs`**
4. **`src/highlighting/mod.rs`**
5. **`src/ui/throbber.rs`**

**Pattern to Find:**
```bash
grep -rn "DraculaTheme::" src/
```

**Replacement Strategy:**

**Before:**
```rust
Style::default().fg(DraculaTheme::CYAN)
```

**After:**
```rust
app.config.get_style_or(Mode::Command, "prompt_fg", Style::default().fg(Color::Cyan))
```

**Or for components (after MIGRATE_2):**
```rust
self.config.get_style_or(Mode::Command, "prompt_fg", Style::default().fg(Color::Cyan))
```

**Key Replacements:**

| DraculaTheme Usage | Config Key | Fallback |
|-------------------|------------|----------|
| `DraculaTheme::YELLOW` | `job_running_fg` | `Color::Yellow` |
| `DraculaTheme::GREEN` | `job_completed_fg` | `Color::Green` |
| `DraculaTheme::RED` | `job_failed_fg` | `Color::Red` |
| `DraculaTheme::CYAN` | `prompt_fg` | `Color::Cyan` |
| `DraculaTheme::PURPLE` | `title_fg` | `Color::Magenta` |
| `DraculaTheme::FOREGROUND` | `normal` | `Color::White` |
| `DraculaTheme::BACKGROUND` | N/A (use default) | `Color::Reset` |
| `DraculaTheme::COMMENT` | N/A (use gray) | `Color::Gray` |
| `DraculaTheme::CURRENT_LINE` | `selected_bg` | `Color::DarkGray` |
| `DraculaTheme::PINK` | `error_fg` | `Color::LightRed` |

**Example Updates:**

**`src/ui/unified_view.rs` (Lines 19-34):**

Before:
```rust
let running_style = app.config
    .get_style(Mode::Jobs, "job_running_fg")
    .unwrap_or_else(|| Style::default().fg(DraculaTheme::YELLOW));
let completed_style = app.config
    .get_style(Mode::Jobs, "job_completed_fg")
    .unwrap_or_else(|| Style::default().fg(DraculaTheme::GREEN));
let failed_style = app.config
    .get_style(Mode::Jobs, "job_failed_fg")
    .unwrap_or_else(|| Style::default().fg(DraculaTheme::RED));
```

After:
```rust
let running_style = app.config
    .get_style_or(Mode::Jobs, "job_running_fg", Style::default().fg(Color::Yellow));
let completed_style = app.config
    .get_style_or(Mode::Jobs, "job_completed_fg", Style::default().fg(Color::Green));
let failed_style = app.config
    .get_style_or(Mode::Jobs, "job_failed_fg", Style::default().fg(Color::Red));
```

---

### Phase 4: Update .config/config.json5

The existing `.config/config.json5` is already in the correct format! However, we need to add job status styles:

**File:** `.config/config.json5`

**Add to "Jobs" mode styles:**
```json5
"Jobs": {
  "normal": "white",
  "selected_fg": "yellow bold",
  "title_fg": "green bold",
  "status_bar_fg": "black",
  "status_bar_bg": "cyan",
  // ADD THESE:
  "job_running_fg": "yellow",
  "job_completed_fg": "green",
  "job_failed_fg": "red bold",
  "job_cancelled_fg": "gray"
}
```

**Add to "Command" mode styles:**
```json5
"Command": {
  "normal": "white",
  "prompt_fg": "cyan bold",
  "cmd_fg": "yellow",
  "success_fg": "green",
  "error_fg": "red bold",
  "title_fg": "green bold",
  "status_bar_fg": "black",
  "status_bar_bg": "blue",
  // ADD THESE:
  "input_bg": "black",
  "cursor_bg": "white",
  "cursor_fg": "black"
}
```

---

### Phase 5: Add Missing Helper Function

The src3/config.rs tests reference `key_event_to_string` but it's not defined. We have two options:

**Option 1: Add the function**
```rust
// Add to src/config.rs after parse_key_sequence()
pub fn key_event_to_string(event: &KeyEvent) -> String {
    let mut parts = Vec::new();

    if event.modifiers.contains(KeyModifiers::CONTROL) {
        parts.push("ctrl");
    }
    if event.modifiers.contains(KeyModifiers::ALT) {
        parts.push("alt");
    }
    if event.modifiers.contains(KeyModifiers::SHIFT) {
        parts.push("shift");
    }

    let key = match event.code {
        KeyCode::Char(c) => c.to_string(),
        KeyCode::Enter => "enter".to_string(),
        KeyCode::Esc => "esc".to_string(),
        KeyCode::Up => "up".to_string(),
        KeyCode::Down => "down".to_string(),
        KeyCode::Left => "left".to_string(),
        KeyCode::Right => "right".to_string(),
        KeyCode::Tab => "tab".to_string(),
        KeyCode::Backspace => "backspace".to_string(),
        KeyCode::Delete => "delete".to_string(),
        KeyCode::Home => "home".to_string(),
        KeyCode::End => "end".to_string(),
        KeyCode::PageUp => "pageup".to_string(),
        KeyCode::PageDown => "pagedown".to_string(),
        KeyCode::F(n) => format!("f{}", n),
        _ => "unknown".to_string(),
    };

    if parts.is_empty() {
        key
    } else {
        format!("{}-{}", parts.join("-"), key)
    }
}
```

**Option 2: Remove the test (Lines 510-519)**

**Recommendation:** Add the function (it's useful for debugging)

---

### Phase 6: Fix Missing Import in config.rs

The src3/config.rs references `crate::app::Mode` but Mode is in `crate::app::types::Mode`:

**File:** `src/config.rs` (Line 12)

**Current:**
```rust
use crate::{action::Action, app::Mode};
```

**Fix:**
```rust
use crate::{action::Action, app::types::Mode};
```

---

## ARCHITECTURAL PATTERNS

### Pattern 1: Config-Driven Keybindings

**Anti-pattern (OLD):**
```rust
// Hardcoded keybinding logic
match key.code {
    KeyCode::Char('q') if key.modifiers.contains(CONTROL) => Action::Quit,
    KeyCode::Up => Action::HistoryPrev,
    // ... 40+ lines
}
```

**Pattern (NEW):**
```rust
// Config-driven keybindings
let action = config.keybindings
    .get(&current_mode)
    .and_then(|bindings| bindings.get(&key_event))
    .cloned();
```

**Benefits:**
- Users customize without recompiling
- Modal keybindings (different per mode)
- Easy to add new commands

---

### Pattern 2: Config-Driven Styles

**Anti-pattern (OLD):**
```rust
// Hardcoded colors
Style::default().fg(DraculaTheme::YELLOW)
```

**Pattern (NEW):**
```rust
// Config-driven styles
config.get_style_or(Mode::Jobs, "job_running_fg", Style::default().fg(Color::Yellow))
```

**Benefits:**
- Users can theme the app
- Support for multiple color schemes
- Fallback to sensible defaults

---

### Pattern 3: Layered Configuration

**Pattern:**
```rust
impl Config {
    pub fn new() -> Result<Self> {
        // 1. Load embedded defaults
        let default_config = json5::from_str(CONFIG)?;

        // 2. Load user config from multiple formats
        let user_config = builder.build()?;

        // 3. Merge: user overrides defaults
        merge_configs(default_config, user_config)
    }
}
```

**Benefits:**
- Always have working defaults
- Users override only what they want
- Support multiple file formats

---

### Pattern 4: XDG Directory Compliance

**Pattern:**
```rust
pub fn get_config_dir() -> PathBuf {
    // 1. Check environment variable
    if let Some(s) = CONFIG_FOLDER.clone() {
        return s;
    }

    // 2. Use XDG directories
    if let Some(proj_dirs) = project_directory() {
        return proj_dirs.config_local_dir().to_path_buf();
    }

    // 3. Fallback to .config
    PathBuf::from(".").join(".config")
}
```

**Benefits:**
- Follows OS conventions
- Environment variable override
- Graceful fallback

---

## CRITICAL IMPLEMENTATION NOTES

### 1. Mode Enum Migration

**Current usages of Mode::Normal and Mode::Insert:**
```bash
grep -r "Mode::Normal\|Mode::Insert" src/
```

**Fix Strategy:**
- Replace `Mode::Normal` with `Mode::Home` or `Mode::Command` depending on context
- Remove `Mode::Insert` (not needed - we're always in "insert" mode when typing)

---

### 2. Config Error Handling

**Important:** `Config::new()` returns `Result<Self, config::ConfigError>`, not `Result<Self>`

**Usage:**
```rust
let config = Config::new()
    .wrap_err("Failed to load configuration")?;
```

Or with custom error handling:
```rust
let config = Config::new().unwrap_or_else(|e| {
    eprintln!("Warning: Failed to load config: {}", e);
    eprintln!("Using defaults from embedded config");
    // Fallback to embedded default
    json5::from_str(include_str!("../.config/config.json5")).unwrap()
});
```

---

### 3. Keybinding Lookup Performance

**Note:** Current implementation iterates all keybindings to find match:
```rust
bindings.iter().find(|(key_seq, _)| key_seq.len() == 1 && key_seq[0] == key)
```

**Optimization (optional):** Convert to HashMap<KeyEvent, Action> for O(1) lookup:
```rust
// In KeyBindings deserialization
let converted_inner_map: HashMap<KeyEvent, Action> = inner_map
    .into_iter()
    .filter_map(|(key_str, cmd)| {
        match parse_key_sequence(&key_str) {
            Ok(mut key_seq) if key_seq.len() == 1 => {
                Some((key_seq.remove(0), cmd))
            }
            _ => None,
        }
    })
    .collect();
```

This would change the type from `HashMap<Vec<KeyEvent>, Action>` to `HashMap<KeyEvent, Action>`.

---

### 4. Style String Format

**Supported formats:**
```
"red"                    -> fg: red
"bold green"             -> fg: green, modifier: BOLD
"yellow on blue"         -> fg: yellow, bg: blue
"underline cyan on black" -> fg: cyan, bg: black, modifier: UNDERLINED
"rgb123"                 -> fg: Color::Indexed(16 + 1*36 + 2*6 + 3)
```

**Not supported:**
- Hex colors (#FF0000)
- RGB tuples (255, 0, 0)
- Named colors beyond the 16 basic ones

**Recommendation:** Document supported formats in config file

---

### 5. Directory Creation

**Important:** Config and data directories are NOT automatically created!

**Add directory creation:**
```rust
// In Config::new() after getting directories
let config_dir = get_config_dir();
let data_dir = get_data_dir();

// Create directories if they don't exist
std::fs::create_dir_all(&config_dir)?;
std::fs::create_dir_all(&data_dir)?;
```

Or handle gracefully:
```rust
if !config_dir.exists() {
    eprintln!("Config directory does not exist: {:?}", config_dir);
    eprintln!("Using embedded default configuration");
}
```

---

## VERIFICATION CRITERIA

### Compilation Success
```bash
cargo check --message-format short --quiet
```
**Must:** Pass with zero warnings

### Zero Duplication
```bash
# Must return ZERO matches
grep -r "impl Default for Config" src/
grep -r "Config::default()" src/
grep -r "KeyCode::Char('q')" src/main.rs | grep "if key.modifiers"

# DraculaTheme should only be in theme.rs (definition)
grep -r "DraculaTheme::" src/ | grep -v "src/ui/theme.rs"
```

### Complete Replacement
```bash
# All must succeed
grep -r "Config::new()" src/
grep -r "config.keybindings" src/
grep -r "config.styles" src/
test -f .config/config.json5
```

### Runtime Verification

**Test 1: Config Loading**
```bash
cargo run
# Expected: Loads without errors
# Expected: Uses keybindings from config.json5
# Expected: Uses styles from config.json5
```

**Test 2: Keybinding Customization**
Edit `.config/config.json5`:
```json5
"Command": {
  "<Ctrl-q>": "Quit",  // Change to Ctrl-q instead of q
}
```
```bash
cargo run
# Press Ctrl-q
# Expected: Application quits
# Press q
# Expected: Types 'q' character
```

**Test 3: Style Customization**
Edit `.config/config.json5`:
```json5
"Jobs": {
  "job_running_fg": "magenta bold",
  "job_completed_fg": "cyan",
}
```
```bash
cargo run
# Execute a command
# Expected: Running jobs show in magenta (not yellow)
# Expected: Completed jobs show in cyan (not green)
```

**Test 4: XDG Directories**
```bash
export CYRUN_CONFIG="/tmp/cyrun_test_config"
export CYRUN_DATA="/tmp/cyrun_test_data"
mkdir -p /tmp/cyrun_test_config
cp .config/config.json5 /tmp/cyrun_test_config/
cargo run
# Expected: Loads config from /tmp/cyrun_test_config/config.json5
# Expected: No errors
```

---

## DEFINITION OF DONE

### Code Changes Complete
- [ ] Mode enum updated in `src/app/types.rs` (removed Normal/Insert)
- [ ] `src/config.rs` completely replaced with src3 version
- [ ] `key_event_to_string()` helper added
- [ ] Mode import fixed (`app::types::Mode` not `app::Mode`)
- [ ] `Config::get_style()` and `Config::get_style_or()` methods added
- [ ] Main.rs updated to use `Config::new()`
- [ ] Main.rs keybinding logic replaced with config lookup
- [ ] All DraculaTheme usages replaced with config.get_style_or()
- [ ] `.config/config.json5` updated with all required style keys

### Quality Gates
- [ ] `cargo check` passes with zero warnings
- [ ] `cargo build` succeeds
- [ ] `cargo run` launches without panic
- [ ] Config loads from file successfully
- [ ] Keybindings work from config
- [ ] Styles apply from config
- [ ] User can customize keybindings
- [ ] User can customize colors
- [ ] XDG directories work

### No Scope Creep
- [ ] NO new keybindings added beyond config system
- [ ] NO new style keys beyond what's needed
- [ ] NO theme picker UI
- [ ] NO config validation beyond what src3 has
- [ ] ONLY migration as specified

---

## FILE-BY-FILE MIGRATION CHECKLIST

### Phase 1: Foundation
- [ ] **`src/app/types.rs`**: Update Mode enum (remove Normal/Insert, add derives)
- [ ] **`src/config.rs`**: Complete replacement with src3/config.rs
- [ ] **`src/config.rs`**: Add `key_event_to_string()` helper
- [ ] **`src/config.rs`**: Fix Mode import path
- [ ] **`src/config.rs`**: Add `Config::get_style()` methods
- [ ] **`.config/config.json5`**: Add missing style keys

### Phase 2: Main Integration
- [ ] **`src/main.rs`**: Line 71 - Update to `Config::new()?`
- [ ] **`src/main.rs`**: Lines 156-196 - Replace keybinding match with config lookup
- [ ] **`src/main.rs`**: Add mode tracking (or default to Mode::Command)

### Phase 3: Style Migration
- [ ] **`src/ui/tab_view.rs`**: Replace DraculaTheme usages (15 locations)
- [ ] **`src/ui/unified_view.rs`**: Replace DraculaTheme usages (10 locations)
- [ ] **`src/ui/command_input.rs`**: Replace DraculaTheme usages (8 locations)
- [ ] **`src/highlighting/mod.rs`**: Replace DraculaTheme usages (12 locations)
- [ ] **`src/ui/throbber.rs`**: Replace DraculaTheme usage (1 location)

### Phase 4: Cleanup
- [ ] Search for any remaining `Mode::Normal` or `Mode::Insert` references
- [ ] Search for any remaining `Config::default()` calls
- [ ] Verify no hardcoded KeyCode matches remain in main.rs
- [ ] Verify DraculaTheme only used in theme.rs (definition)

---

## ROLLBACK PLAN

If config loading fails:

### Step 1: Git Restore
```bash
git checkout src/config.rs
git checkout src/app/types.rs
git checkout src/main.rs
git checkout .config/config.json5
```

### Step 2: Test
```bash
cargo run
```

### Step 3: Report Issue
Document what failed:
- Config parsing error?
- Keybinding not working?
- Style not applying?
- Directory issue?

### Step 4: Fix and Retry
Don't continue to MIGRATE_4 until this is working

---

## RESEARCH CITATIONS

### Source Files Referenced

**Target Implementation:**
- [src3/config.rs](../src3/config.rs) - Full config system (540 lines)
- [src3/types.rs](../src3/types.rs) - Mode enum with derives (148 lines)
- [.config/config.json5](../.config/config.json5) - Example config file (68 lines)

**Current Implementation:**
- [src/config.rs](../src/config.rs) - Simple config (109 lines) - TO BE REPLACED
- [src/app/types.rs](../src/app/types.rs) - Current Mode enum - TO BE UPDATED
- [src/main.rs](../src/main.rs) - Hardcoded keybindings (lines 156-196) - TO BE REPLACED

**Files to Update:**
- [src/ui/tab_view.rs](../src/ui/tab_view.rs) - 15 DraculaTheme usages
- [src/ui/unified_view.rs](../src/ui/unified_view.rs) - 10 DraculaTheme usages
- [src/ui/command_input.rs](../src/ui/command_input.rs) - 8 DraculaTheme usages
- [src/highlighting/mod.rs](../src/highlighting/mod.rs) - 12 DraculaTheme usages
- [src/ui/throbber.rs](../src/ui/throbber.rs) - 1 DraculaTheme usage

### Dependencies

**Already in Cargo.toml:**
- `config = "0.15.11"` (latest: 0.15.18) - consider updating
- `json5 = "0.4.1"`
- `serde = "1.0.219"`
- `directories = "6.0.0"`
- `derive_deref = "1.1.1"`
- `lazy_static = "1.5.0"`

**No new dependencies needed!**

---

## IMPLEMENTATION EXAMPLES

### Example 1: Keybinding Lookup

**Before (main.rs):**
```rust
match key.code {
    KeyCode::Up => {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            Some(Action::ScrollUp)
        } else {
            Some(Action::HistoryPrev)
        }
    }
    // ...
}
```

**After (main.rs):**
```rust
let current_mode = Mode::Command; // Or track in App
let action = app.config.keybindings
    .get(&current_mode)
    .and_then(|bindings| {
        bindings.iter()
            .find(|(key_seq, _)| key_seq.len() == 1 && key_seq[0] == key)
            .map(|(_, action)| action.clone())
    })
    .or_else(|| {
        // Fallback for character input
        match key.code {
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                Some(Action::InsertChar(c))
            }
            _ => None,
        }
    });
```

**Config file (.config/config.json5):**
```json5
"Command": {
  "<Up>": "HistoryPrev",
  "<Ctrl-Up>": "ScrollUp",
}
```

---

### Example 2: Style Lookup

**Before (ui/tab_view.rs):**
```rust
let running_style = app.config
    .get_style(Mode::Jobs, "job_running_fg")
    .unwrap_or_else(|| Style::default().fg(DraculaTheme::YELLOW));
```

**After (ui/tab_view.rs):**
```rust
let running_style = app.config
    .get_style_or(Mode::Jobs, "job_running_fg", Style::default().fg(Color::Yellow));
```

**Config file (.config/config.json5):**
```json5
"Jobs": {
  "job_running_fg": "yellow",
  "job_completed_fg": "green bold",
  "job_failed_fg": "red bold"
}
```

---

### Example 3: User Customization

**User wants vim-style keybindings:**

Edit `~/.config/cyrun/config.json5`:
```json5
{
  "keybindings": {
    "Command": {
      "<Up>": "HistoryPrev",
      "<Down>": "HistoryNext",
      // Add vim-style
      "<k>": "HistoryPrev",
      "<j>": "HistoryNext",
    },
    "Jobs": {
      "<Up>": "JobPrev",
      "<Down>": "JobNext",
      // Add vim-style
      "<k>": "JobPrev",
      "<j>": "JobNext",
    }
  }
}
```

**User wants solarized theme:**

Edit `~/.config/cyrun/config.json5`:
```json5
{
  "styles": {
    "Command": {
      "prompt_fg": "cyan",
      "cmd_fg": "blue",
      "success_fg": "green",
      "error_fg": "red"
    },
    "Jobs": {
      "job_running_fg": "blue",
      "job_completed_fg": "cyan",
      "job_failed_fg": "magenta"
    }
  }
}
```

---

**Task File:** `/Volumes/samsung_t9/projects/cyterm/task/MIGRATE_3_CONFIG_SYSTEM.md`
**Last Updated:** 2025-10-11
**Priority:** HIGH - Enables user customization
**Estimated Effort:** 6-8 hours (replacement + integration + testing)
**Status:** READY FOR IMPLEMENTATION with complete specifications
**Dependencies:** All required crates already in Cargo.toml
