use crate::app::types::HistoryEntry;
use crate::highlighting;

/// Process built-in slash commands
pub fn process_slash_command(
    command: &str,
    entries: &mut Vec<HistoryEntry>,
    command_history: &mut Vec<String>,
) -> CommandResult {
    match command {
        "/jobs" | ":j" => {
            // Switch to jobs view
            CommandResult::SwitchView {
                tab: 0,
                unified: false,
            }
        }
        "/logs" | ":l" => {
            // Switch to logs view
            CommandResult::SwitchView {
                tab: 1,
                unified: false,
            }
        }
        "/repl" | ":r" => {
            // Switch to REPL view
            CommandResult::SwitchView {
                tab: 0,
                unified: true,
            }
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

/// Add an entry to the command history
pub fn add_entry(
    entries: &mut Vec<HistoryEntry>,
    command: String,
    output: String,
    status: String,
    screen: Option<vt100::Screen>,
) {
    // Extract language from command for syntax highlighting
    let cmd_parts: Vec<&str> = command.split_whitespace().collect();
    let lang = if cmd_parts.len() > 1 {
        // Try to detect language from command output
        if cmd_parts[0] == "cat" || cmd_parts[0] == "less" || cmd_parts[0] == "more" {
            highlighting::get_syntax_for_file(cmd_parts[1])
        } else {
            None
        }
    } else {
        None
    };

    // Apply syntax highlighting if a language was detected
    let highlighted = highlighting::highlight_text(&output, lang);

    entries.push(HistoryEntry {
        command,
        output,
        status,
        highlighted_output: highlighted,
        screen,
    });
}

/// Results of command processing
pub enum CommandResult {
    /// Command was handled internally
    CommandHandled,
    /// Command should be passed to the shell
    NotHandled,
    /// Switch to a different view
    SwitchView { tab: usize, unified: bool },
    /// Quit the application
    Quit,
}
