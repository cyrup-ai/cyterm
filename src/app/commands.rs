use crate::app::types::HistoryEntry;

/// Process built-in slash commands
pub fn process_slash_command(
    command: &str,
    entries: &mut Vec<HistoryEntry>,
    command_history: &mut Vec<String>,
) -> CommandResult {
    match command {
        "/jobs" | ":j" => {
            // Switch to jobs view
            CommandResult::SwitchView { unified: false }
        }
        "/logs" | ":l" => {
            // Switch to logs view
            CommandResult::SwitchView { unified: false }
        }
        "/repl" | ":r" => {
            // Switch to REPL view
            CommandResult::SwitchView { unified: true }
        }
        "/help" | ":h" => {
            // Create a help entry
            let help_text = "\
CyRun Help:
-----------
/jobs or :j  - Switch to jobs view (tab mode)
/logs or :l  - Switch to logs view (tab mode)
/repl or :r  - Switch to REPL view (scrolling history)
/help or :h  - Show this help message
/clear or :c - Clear command history
/quit or :q  - Exit application

Navigation:
- Tab to switch between views in tab mode
- Up/Down to navigate entries or command history
- Ctrl+Up/Down to scroll history
- PageUp/PageDown for faster scrolling
- Tab to complete commands
- Ctrl+C or Ctrl+Q to quit
";

            // Add help entry
            entries.push(HistoryEntry {
                command: "help".to_string(),
                output: help_text.to_string(),
                status: "Completed".to_string(),
                highlighted_output: None,
                screen: None,
            });

            CommandResult::CommandHandled
        }
        "/clear" | ":c" => {
            // Clear history
            command_history.clear();
            entries.clear();
            CommandResult::CommandHandled
        }
        "/quit" | ":q" => {
            // Signal to quit
            CommandResult::Quit
        }
        _ => {
            // Not a special command
            CommandResult::NotHandled
        }
    }
}

/// Results of command processing
pub enum CommandResult {
    /// Command was handled internally
    CommandHandled,
    /// Command should be passed to the shell
    NotHandled,
    /// Switch to a different view
    SwitchView { unified: bool },
    /// Quit the application
    Quit,
}
