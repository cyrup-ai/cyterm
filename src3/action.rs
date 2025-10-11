use serde::{Deserialize, Serialize};
use strum::Display;

#[derive(Debug, Clone, PartialEq, Eq, Display, Serialize, Deserialize)]
pub enum Action {
    Tick,
    Render,
    Resize(u16, u16),
    Suspend,
    Resume,
    Quit,
    ClearScreen,
    Error(String),
    Help,
    // Command mode actions
    ExecuteCommand,
    HistoryPrev,
    HistoryNext,
    CommandComplete,
    CursorLeft,
    CursorRight,
    CursorUp,
    CursorDown,
    Backspace,
    Delete,
    // Job mode actions
    JobPrev,
    JobNext,
    ScrollUp,
    ScrollDown,
    // Mode switching
    CommandMode,
    JobsMode,
    ToggleView,
    SwitchView { tab: usize, unified: bool },
    // History management
    ClearHistory,
    // Command execution
    RunCommand(String),
}
