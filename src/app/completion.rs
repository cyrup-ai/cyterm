/// Handle tab completions for commands
pub fn get_completions(command_input: &str) -> Vec<String> {
    let input = command_input.trim();

    // First, handle internal commands
    if input.starts_with('/') || input.starts_with(':') {
        let commands = vec![
            "/jobs", "/logs", "/repl", "/help", "/clear", "/quit", ":j", ":l", ":r", ":h", ":c",
            ":q",
        ];

        // Filter commands that start with the current input
        return commands
            .into_iter()
            .filter(|cmd| cmd.starts_with(input))
            .map(|cmd| cmd.to_string())
            .collect();
    }

    // For shell commands, try to get completions from zsh
    // This only works for a basic set of commands and files
    if !input.is_empty() {
        let words: Vec<&str> = input.split_whitespace().collect();

        // Only try to complete the last word
        if let Some(last_word) = words.last() {
            let mut completions = Vec::new();

            // Try to complete files in the current directory
            if last_word.contains('/') || !last_word.starts_with('-') {
                let base_dir = if last_word.contains('/') {
                    std::path::Path::new(last_word)
                        .parent()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_else(|| ".".to_string())
                } else {
                    ".".to_string()
                };

                let file_prefix = std::path::Path::new(last_word)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| last_word.to_string());

                // Try to read the directory and filter matching entries
                let base_dir_clone = base_dir.clone(); // Clone to avoid move
                if let Ok(entries) = std::fs::read_dir(&base_dir) {
                    for entry in entries.flatten() {
                        if let Some(name) = entry.file_name().to_str() {
                            if name.starts_with(&file_prefix) {
                                let path = if base_dir_clone == "." {
                                    name.to_string()
                                } else {
                                    format!("{}/{}", base_dir_clone, name)
                                };

                                // Add trailing slash for directories
                                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                                    completions.push(format!("{}/", path));
                                } else {
                                    completions.push(path);
                                }
                            }
                        }
                    }
                }
            }

            // If we have completions, replace the last word with them
            if !completions.is_empty() {
                return completions
                    .into_iter()
                    .map(|completion| {
                        let mut result = words[..words.len() - 1].join(" ");
                        if !result.is_empty() {
                            result.push(' ');
                        }
                        result.push_str(&completion);
                        result
                    })
                    .collect();
            }
        }
    }

    // No completions found
    Vec::new()
}

/// Apply tab completion to the current input
pub fn complete_command(command_input: &mut String, completions: &[String]) {
    if let Some(completion) = completions.first() {
        *command_input = completion.to_string();
    }
}
