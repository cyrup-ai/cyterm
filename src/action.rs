use serde::{Deserialize, Serialize};
use strum::Display;

#[derive(Debug, Clone, PartialEq, Eq, Display, Serialize, Deserialize)]
pub enum Action {
    // Application lifecycle
    Tick,
    Render,
    Resize(u16, u16),
    Suspend,
    Resume,
    Quit,
    ClearScreen,
    Error(String),
    Help,

    // Text input (ADDED for src/ compatibility)
    InsertChar(char),
    InsertNewline,

    // Command mode actions
    ExecuteCommand,
    HistoryPrev,
    HistoryNext,
    CommandComplete,
    CommandCompleteReverse,

    // Cursor movement
    CursorLeft,
    CursorRight,
    CursorUp,
    CursorDown,

    // Editing
    Backspace,
    Delete,

    // Job navigation
    JobPrev,
    JobNext,

    // Scrolling
    ScrollUp,
    ScrollDown,
    PageUp,   // ADDED
    PageDown, // ADDED

    // Mode switching
    CommandMode,
    JobsMode,
    ToggleView,
    ToggleTab, // ADDED
    SwitchView { unified: bool },

    // History management
    ClearHistory,

    // Command execution
    RunCommand(String),

    // Component-specific actions
    Clear,
    ToggleHelp,
    ToggleFps,

    // Completion Manager
    ToggleCompletionManager,

    // Interactive mode toggle
    ToggleInteractiveMode,

    // Job cancellation
    CancelSelectedJob, // Cancel currently selected job in Jobs view
    CancelAllJobs,     // Cancel all running jobs
}
