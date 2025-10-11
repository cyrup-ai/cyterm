use crate::app::App;

/// Process built-in slash commands
pub fn process_slash_command(command: &str, app: &App) -> CommandResult {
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
            let help_text = "\
CyRun Help:
-----------
/jobs or :j            - Switch to jobs view (tab mode)
/logs or :l            - Switch to logs view (tab mode)
/repl or :r            - Switch to REPL view (scrolling history)
/help or :h            - Show this help message
/clear or :c           - Clear command history
/quit or :q            - Exit application
/addcmd <cmd>          - Add command to completion
/addkw <kw>            - Add keyword to completion
/rmcmd <cmd>           - Remove command from completion
/rmkw <kw>             - Remove keyword from completion
/listcmds              - List all completion commands
/listkws               - List all completion keywords

Navigation:
- Tab to switch between views in tab mode
- Up/Down to navigate entries or command history
- Ctrl+Up/Down to scroll history
- PageUp/PageDown for faster scrolling
- Tab to complete commands
- Ctrl+C or Ctrl+Q to quit
";

            CommandResult::CommandHandled {
                message: Some(help_text.to_string()),
                status: CommandStatus::Info,
            }
        }
        "/clear" | ":c" => CommandResult::CommandHandled {
            message: Some("✓ History cleared".to_string()),
            status: CommandStatus::Success,
        },
        "/quit" | ":q" => {
            // Signal to quit
            CommandResult::Quit
        }
        cmd if cmd.starts_with("/addcmd ") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();

            if parts.len() < 2 {
                return CommandResult::CommandHandled {
                    message: Some(
                        "✗ Error: Command name required. Usage: /addcmd <command>".to_string(),
                    ),
                    status: CommandStatus::Error,
                };
            }

            if parts.len() > 2 {
                return CommandResult::CommandHandled {
                    message: Some(format!(
                        "✗ Error: Command cannot contain spaces. Use /addcmd {}",
                        parts[1]
                    )),
                    status: CommandStatus::Error,
                };
            }

            let new_command = parts[1].to_string();
            app.add_completion_command(new_command.clone());

            CommandResult::CommandHandled {
                message: Some(format!("✓ Added command: {}", new_command)),
                status: CommandStatus::Success,
            }
        }
        cmd if cmd.starts_with("/addkw ") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();

            if parts.len() < 2 {
                return CommandResult::CommandHandled {
                    message: Some("✗ Error: Keyword required. Usage: /addkw <keyword>".to_string()),
                    status: CommandStatus::Error,
                };
            }

            if parts.len() > 2 {
                return CommandResult::CommandHandled {
                    message: Some("✗ Error: Keyword cannot contain spaces".to_string()),
                    status: CommandStatus::Error,
                };
            }

            let new_keyword = parts[1].to_string();
            app.add_completion_keyword(new_keyword.clone());

            CommandResult::CommandHandled {
                message: Some(format!("✓ Added keyword: {}", new_keyword)),
                status: CommandStatus::Success,
            }
        }
        cmd if cmd.starts_with("/rmcmd ") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();

            if parts.len() < 2 {
                return CommandResult::CommandHandled {
                    message: Some(
                        "✗ Error: Command name required. Usage: /rmcmd <command>".to_string(),
                    ),
                    status: CommandStatus::Error,
                };
            }

            if parts.len() > 2 {
                return CommandResult::CommandHandled {
                    message: Some(format!(
                        "✗ Error: Command cannot contain spaces. Use /rmcmd {}",
                        parts[1]
                    )),
                    status: CommandStatus::Error,
                };
            }

            let command = parts[1].to_string();
            let removed = app.remove_completion_command(command.clone());

            if removed {
                CommandResult::CommandHandled {
                    message: Some(format!("✓ Removed command: {}", command)),
                    status: CommandStatus::Success,
                }
            } else {
                CommandResult::CommandHandled {
                    message: Some(format!("✗ Command not found: {}", command)),
                    status: CommandStatus::Error,
                }
            }
        }
        cmd if cmd.starts_with("/rmkw ") => {
            let parts: Vec<&str> = cmd.split_whitespace().collect();

            if parts.len() < 2 {
                return CommandResult::CommandHandled {
                    message: Some("✗ Error: Keyword required. Usage: /rmkw <keyword>".to_string()),
                    status: CommandStatus::Error,
                };
            }

            if parts.len() > 2 {
                return CommandResult::CommandHandled {
                    message: Some("✗ Error: Keyword cannot contain spaces".to_string()),
                    status: CommandStatus::Error,
                };
            }

            let keyword = parts[1].to_string();
            let removed = app.remove_completion_keyword(keyword.clone());

            if removed {
                CommandResult::CommandHandled {
                    message: Some(format!("✓ Removed keyword: {}", keyword)),
                    status: CommandStatus::Success,
                }
            } else {
                CommandResult::CommandHandled {
                    message: Some(format!("✗ Keyword not found: {}", keyword)),
                    status: CommandStatus::Error,
                }
            }
        }
        "/listcmds" => {
            let commands = app.list_completion_commands();

            if commands.is_empty() {
                CommandResult::CommandHandled {
                    message: Some("No completion commands available".to_string()),
                    status: CommandStatus::Info,
                }
            } else {
                let mut message = format!("Completion Commands ({}):\n", commands.len());
                for cmd in commands {
                    message.push_str(&format!("  {}\n", cmd));
                }
                CommandResult::CommandHandled {
                    message: Some(message),
                    status: CommandStatus::Info,
                }
            }
        }
        "/listkws" => {
            let keywords = app.list_completion_keywords();

            if keywords.is_empty() {
                CommandResult::CommandHandled {
                    message: Some("No completion keywords available".to_string()),
                    status: CommandStatus::Info,
                }
            } else {
                let mut message = format!("Completion Keywords ({}):\n", keywords.len());
                for kw in keywords {
                    message.push_str(&format!("  {}\n", kw));
                }
                CommandResult::CommandHandled {
                    message: Some(message),
                    status: CommandStatus::Info,
                }
            }
        }
        _ => {
            // Not a special command
            CommandResult::NotHandled
        }
    }
}

/// Results of command processing
#[derive(Debug, Clone)]
pub enum CommandResult {
    /// Command was handled internally
    CommandHandled {
        message: Option<String>,
        status: CommandStatus,
    },
    /// Command should be passed to the shell
    NotHandled,
    /// Switch to a different view
    SwitchView { unified: bool },
    /// Quit the application
    Quit,
}

/// Status of a command execution
#[derive(Debug, Clone)]
pub enum CommandStatus {
    Success,
    Error,
    Info,
}

impl CommandStatus {
    pub fn as_str(&self) -> &str {
        match self {
            CommandStatus::Success => "Completed",
            CommandStatus::Error => "Error",
            CommandStatus::Info => "Info",
        }
    }
}
