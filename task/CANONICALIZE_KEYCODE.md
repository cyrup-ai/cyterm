# CANONICALIZE: KeyCode - Highlander Rules (There Can Be Only ONE)

## STATUS: CRITICAL - DUPLICATE TYPES
## PRIORITY: HIGHEST

---

## CORE PRINCIPLE

**ABSOLUTE CANONICALIZATION**: The codebase currently has TWO KeyCode enums. This is UNACCEPTABLE. We use `crossterm::event::KeyCode` EVERYWHERE. The custom enum in `terminal.rs` must be ELIMINATED and every call site must be updated.

---

## THE PROBLEM

**TWO KeyCode enums exist:**

### Enum 1: `crossterm::event::KeyCode` (WINNER - Industry Standard)
**Location**: External crate
**Usage**:
- `src/app/mod.rs:662` - Key event handling
- `src/config.rs:4` - Config key parsing
- EVERYWHERE in the app layer

**Features**:
- Full keyboard spec: Char, F(u8), Media keys, Modifiers
- Battle-tested, maintained by crossterm team
- Handles ALL terminal input scenarios
- Supports KeyEventKind (Press, Release, Repeat)

### Enum 2: Custom `KeyCode` (LOSER - Must Be Deleted)
**Location**: `src/executor/terminal.rs:330-345`
**Status**: ⚠️ NEVER USED (compiler warns)
**Lines**: 16 lines of duplicate code

```rust
/// Keyboard key codes for terminal input
#[derive(Debug, Clone, Copy)]
pub enum KeyCode {
    Backspace,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Tab,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Esc,
    // Add other key codes as needed
}
```

**Methods Using Custom KeyCode**:
1. `send_keycode(&self, code: KeyCode)` - terminal.rs:260-281
2. `process_keyboard_event(&self, key_event: &crossterm::event::KeyEvent)` - terminal.rs:288-315

---

## WHY THIS IS WRONG

1. **Duplication**: 13 variants replicate what crossterm already provides
2. **Incomplete**: Missing F keys, media keys, modifier keys, KeyPad variants
3. **Maintenance burden**: Changes to keyboard handling require updating two places
4. **Type confusion**: Which KeyCode should new code use?
5. **Dead code**: Compiler warns enum is never used because app layer uses crossterm
6. **Not Extensible**: Comment says "Add other key codes as needed" - WHY? Crossterm has them all!

---

## THE SOLUTION: Eliminate Custom KeyCode

### Step 1: Update `send_keycode()` Signature

**File**: `src/executor/terminal.rs:260-281`

**Current**:
```rust
pub async fn send_keycode(&self, code: KeyCode) -> Result<()> {
    let bytes = match code {
        KeyCode::Backspace => Bytes::from(vec![8]),
        KeyCode::Enter => Bytes::from(vec![b'\n']),
        KeyCode::Left => Bytes::from(vec![27, 91, 68]),
        // ... 10 more variants
    };
    self.send_input(bytes).await
}
```

**Replace With**:
```rust
pub async fn send_keycode(&self, code: crossterm::event::KeyCode) -> Result<()> {
    use crossterm::event::KeyCode as K;

    let bytes = match code {
        // Basic keys
        K::Char(c) => Bytes::from(c.to_string().into_bytes()),
        K::Backspace => Bytes::from(vec![8]),
        K::Enter => Bytes::from(vec![b'\n']),
        K::Tab => Bytes::from(vec![9]),
        K::Esc => Bytes::from(vec![27]),

        // Arrow keys (ANSI escape sequences)
        K::Left => Bytes::from(vec![27, 91, 68]),    // ESC [ D
        K::Right => Bytes::from(vec![27, 91, 67]),   // ESC [ C
        K::Up => Bytes::from(vec![27, 91, 65]),      // ESC [ A
        K::Down => Bytes::from(vec![27, 91, 66]),    // ESC [ B

        // Editing keys
        K::Delete => Bytes::from(vec![27, 91, 51, 126]),  // ESC [ 3 ~
        K::Insert => Bytes::from(vec![27, 91, 50, 126]),  // ESC [ 2 ~
        K::Home => Bytes::from(vec![27, 79, 72]),         // ESC O H
        K::End => Bytes::from(vec![27, 79, 70]),          // ESC O F
        K::PageUp => Bytes::from(vec![27, 91, 53, 126]),  // ESC [ 5 ~
        K::PageDown => Bytes::from(vec![27, 91, 54, 126]), // ESC [ 6 ~

        // Function keys (F1-F12)
        K::F(1) => Bytes::from(vec![27, 79, 80]),         // ESC O P
        K::F(2) => Bytes::from(vec![27, 79, 81]),         // ESC O Q
        K::F(3) => Bytes::from(vec![27, 79, 82]),         // ESC O R
        K::F(4) => Bytes::from(vec![27, 79, 83]),         // ESC O S
        K::F(5) => Bytes::from(vec![27, 91, 49, 53, 126]), // ESC [ 15 ~
        K::F(6) => Bytes::from(vec![27, 91, 49, 55, 126]), // ESC [ 17 ~
        K::F(7) => Bytes::from(vec![27, 91, 49, 56, 126]), // ESC [ 18 ~
        K::F(8) => Bytes::from(vec![27, 91, 49, 57, 126]), // ESC [ 19 ~
        K::F(9) => Bytes::from(vec![27, 91, 50, 48, 126]), // ESC [ 20 ~
        K::F(10) => Bytes::from(vec![27, 91, 50, 49, 126]), // ESC [ 21 ~
        K::F(11) => Bytes::from(vec![27, 91, 50, 51, 126]), // ESC [ 23 ~
        K::F(12) => Bytes::from(vec![27, 91, 50, 52, 126]), // ESC [ 24 ~
        K::F(n) => {
            // F13+ keys - use generic escape sequence
            tracing::warn!("Function key F{} not supported, ignoring", n);
            return Ok(());
        }

        // BackTab (Shift+Tab)
        K::BackTab => Bytes::from(vec![27, 91, 90]),  // ESC [ Z

        // Special keys - log warning and ignore
        K::CapsLock | K::ScrollLock | K::NumLock | K::PrintScreen |
        K::Pause | K::Menu | K::KeypadBegin => {
            tracing::debug!("Special key {:?} ignored", code);
            return Ok(());
        }

        // Modifier keys alone - ignore (only useful in combination)
        K::Modifier(_) => {
            return Ok(());
        }

        // Media keys - not supported in terminal context
        K::Media(_) => {
            tracing::debug!("Media key {:?} not supported in PTY", code);
            return Ok(());
        }

        // Null key - ignore
        K::Null => return Ok(()),
    };

    self.send_input(bytes).await
}
```

**Key Improvements**:
- Handles ALL crossterm KeyCode variants (not just 13)
- Adds F1-F12 support (was missing!)
- Adds Insert key support
- Gracefully ignores unsupported keys (media, modifiers alone)
- Logs warnings for edge cases
- Uses proper ANSI escape sequences

### Step 2: Update `process_keyboard_event()`

**File**: `src/executor/terminal.rs:288-315`

**Current**:
```rust
pub async fn process_keyboard_event(
    &self,
    key_event: &crossterm::event::KeyEvent,
) -> Result<()> {
    use crossterm::event::KeyCode as CrosstermKeyCode;

    if key_event.kind == crossterm::event::KeyEventKind::Press {
        match key_event.code {
            CrosstermKeyCode::Char(c) => self.send_char(c).await?,
            CrosstermKeyCode::Backspace => self.send_keycode(KeyCode::Backspace).await?,
            CrosstermKeyCode::Enter => self.send_keycode(KeyCode::Enter).await?,
            // ... converts to custom KeyCode
        }
    }
    Ok(())
}
```

**Replace With**:
```rust
pub async fn process_keyboard_event(
    &self,
    key_event: &crossterm::event::KeyEvent,
) -> Result<()> {
    // Only process key press events (ignore release, repeat)
    if key_event.kind == crossterm::event::KeyEventKind::Press {
        match key_event.code {
            crossterm::event::KeyCode::Char(c) => self.send_char(c).await?,
            // All other keys go through send_keycode with the SAME KeyCode type
            code => self.send_keycode(code).await?,
        }
    }
    Ok(())
}
```

**Key Improvements**:
- No type conversion needed!
- Passes crossterm KeyCode directly to send_keycode
- Simplified from 20 lines to 12 lines
- Handles ALL keys automatically (F keys, media keys, etc.)

### Step 3: Delete Custom KeyCode Enum

**File**: `src/executor/terminal.rs:328-345`

**Action**: DELETE THESE LINES

```rust
/// Keyboard key codes for terminal input
#[derive(Debug, Clone, Copy)]
pub enum KeyCode {
    Backspace,
    Enter,
    Left,
    Right,
    Up,
    Down,
    Tab,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Esc,
    // Add other key codes as needed
}
```

**Reason**: COMPLETELY REDUNDANT. Crossterm provides everything we need.

### Step 4: Update send_char() for Consistency

**File**: `src/executor/terminal.rs:251-254`

**Current**:
```rust
pub async fn send_char(&self, c: char) -> Result<()> {
    self.send_input(Bytes::from(c.to_string().into_bytes())).await
}
```

**Keep As-Is**: This is fine. It's a convenience wrapper and doesn't duplicate KeyCode.

---

## VERIFICATION PROCEDURE

### Test 1: Basic Keys
```rust
// In a test or manual verification:
let terminal = Terminal::new(TermSize { rows: 24, cols: 80 });
terminal.init(cmd).await?;

// Test that basic keys work
terminal.send_keycode(crossterm::event::KeyCode::Enter).await?;
terminal.send_keycode(crossterm::event::KeyCode::Backspace).await?;
terminal.send_keycode(crossterm::event::KeyCode::Tab).await?;
```

### Test 2: Arrow Keys
```rust
terminal.send_keycode(crossterm::event::KeyCode::Left).await?;
terminal.send_keycode(crossterm::event::KeyCode::Right).await?;
terminal.send_keycode(crossterm::event::KeyCode::Up).await?;
terminal.send_keycode(crossterm::event::KeyCode::Down).await?;
```

### Test 3: Function Keys (NEW!)
```rust
// F keys now work (previously unsupported!)
terminal.send_keycode(crossterm::event::KeyCode::F(1)).await?;
terminal.send_keycode(crossterm::event::KeyCode::F(12)).await?;
```

### Test 4: process_keyboard_event
```rust
let key_event = crossterm::event::KeyEvent::new(
    crossterm::event::KeyCode::Enter,
    crossterm::event::KeyModifiers::NONE
);
terminal.process_keyboard_event(&key_event).await?;
// Should send Enter key to PTY
```

### Test 5: Compilation Check
```bash
# Must compile with ZERO warnings about unused KeyCode enum
cargo check --message-format short --quiet

# Expected: No "enum `KeyCode` is never used" warning
# Expected: No "methods ... are never used" warnings for send_keycode/process_keyboard_event
```

---

## ANSI ESCAPE SEQUENCE REFERENCE

For maintainers, here's the escape sequence spec we're implementing:

```
Basic Control:
- Backspace: 0x08 (BS)
- Tab: 0x09 (HT)
- Enter: 0x0A (LF)
- Escape: 0x1B (ESC)

Arrow Keys (CSI sequences):
- Up: ESC [ A
- Down: ESC [ B
- Right: ESC [ C
- Left: ESC [ D

Function Keys (varies by terminal):
- F1-F4: ESC O P/Q/R/S
- F5-F12: ESC [ n ~ (where n is 15,17,18,19,20,21,23,24)

Editing Keys:
- Insert: ESC [ 2 ~
- Delete: ESC [ 3 ~
- Home: ESC O H (or ESC [ H)
- End: ESC O F (or ESC [ F)
- PageUp: ESC [ 5 ~
- PageDown: ESC [ 6 ~

Shift+Tab:
- BackTab: ESC [ Z
```

**Reference**: VT100/VT220 terminal specification

---

## FILES TO MODIFY

### Required Changes

1. **`src/executor/terminal.rs`**
   - Delete custom KeyCode enum (lines 328-345): ~18 lines deleted
   - Rewrite send_keycode() method (lines 260-281): ~60 lines (was 22, now ~60 with full support)
   - Simplify process_keyboard_event() (lines 288-315): ~15 lines (was 28)
   - **Net**: -18 lines enum, +38 lines in send_keycode, -13 lines in process, **+7 lines total**

**Total Changes**: ~1 file, +7 net lines, MUCH more functionality

---

## CALL SITE ANALYSIS

**Good News**: Since the custom KeyCode enum was never used, there are NO call sites to update!

The compiler currently warns:
```
warning: enum `KeyCode` is never used
warning: methods `send_char`, `send_keycode`, `process_keyboard_event` are never used
```

After this canonicalization:
- IF `send_keycode()` or `process_keyboard_event()` get wired up elsewhere, they'll work with crossterm KeyCode
- IF they remain unused, we create a separate task to either wire them up or delete them

---

## COMPLEXITY CONSIDERATIONS

### Why Keep send_keycode() Method?

Even after canonicalization, `send_keycode()` provides value:
1. **Abstraction**: Hides ANSI escape sequence complexity
2. **Logging**: Can add tracing for debugging key input
3. **Testing**: Easier to mock than raw byte sequences
4. **Error Handling**: Can validate and warn on unsupported keys

### Why Not Just Use send_input()?

Could do:
```rust
terminal.send_input(Bytes::from(vec![27, 91, 65])).await?; // Up arrow
```

But that's:
- Hard to read (what is [27, 91, 65]?)
- Error-prone (easy to typo escape sequences)
- Not self-documenting

Better:
```rust
terminal.send_keycode(crossterm::event::KeyCode::Up).await?;
```

---

## DEFINITION OF DONE

- ✅ Custom KeyCode enum deleted from terminal.rs
- ✅ `send_keycode()` signature changed to accept `crossterm::event::KeyCode`
- ✅ `send_keycode()` handles ALL crossterm KeyCode variants (not just 13)
- ✅ F1-F12 function keys now supported
- ✅ `process_keyboard_event()` simplified to pass through crossterm KeyCode directly
- ✅ Compilation succeeds with zero warnings about KeyCode
- ✅ Manual testing confirms keys work in PTY (arrow keys, F keys, etc.)
- ✅ Code is more maintainable (one canonical KeyCode source)

---

## FUTURE ENHANCEMENTS (Out of Scope)

1. **Modifier Key Combinations**: Handle Ctrl+Left, Shift+F1, etc.
   - Would require parsing KeyEvent.modifiers and sending modified escape sequences
   - Example: Ctrl+Left = ESC [ 1 ; 5 D

2. **Alt/Meta Key Sequences**: Alt+char sends ESC prefix
   - Example: Alt+a = ESC a

3. **Bracketed Paste Mode**: Handle pasted text specially
   - Would send ESC [ 200 ~ before paste, ESC [ 201 ~ after

4. **Mouse Input**: Convert mouse events to escape sequences
   - SGR mouse protocol: ESC [ < button ; x ; y M/m

All of these are possible now that we use crossterm KeyCode!

---

## REFERENCES

- **crossterm KeyCode enum**: https://docs.rs/crossterm/latest/crossterm/event/enum.KeyCode.html
- **VT100 escape sequences**: https://vt100.net/docs/vt100-ug/chapter3.html
- **ANSI terminal codes**: https://gist.github.com/fnky/458719343aabd01cfb17a3a4f7296797
- **Existing usage**: `src/app/mod.rs:662`, `src/config.rs:4`

---

## COMPLIANCE WITH CONVENTIONS

From [`CLAUDE.md`](../CLAUDE.md):

- ✅ **WRITE THE MINIMAL AMOUNT OF CODE**: +7 net lines but gains F key support
- ✅ **No unused code**: Deletes never-used enum
- ✅ **REAL WORLD Rules**: No TODOs, production-quality ANSI escape sequences
- ✅ **Error Handling**: Proper logging for unsupported keys, no panics
- ✅ **Style**: Uses tracing, proper Result types, snake_case

---

## SUMMARY

**What**: Eliminate custom KeyCode enum, use crossterm everywhere
**Why**: DRY principle, less maintenance, more features (F keys!)
**How**: Delete enum, update method signatures, add full ANSI escape sequences
**Effort**: ~1 hour (implementation + testing)
**Risk**: Low (enum was never used, so no existing dependencies)
**Value**: Canonical KeyCode, better maintainability, F key support

---

**THERE CAN BE ONLY ONE KeyCode. And it shall be crossterm's.**

---

## END OF SPECIFICATION
