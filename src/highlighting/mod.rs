use ratatui::style::{Color, Modifier, Style};

/// Highlight a shell command with simple syntax highlighting
pub fn highlight_shell_command(cmd: &str) -> Vec<(Style, String)> {
    let mut result = Vec::new();

    // Simple tokens to highlight - keywords and features of shells
    let keywords = [
        "if", "then", "else", "elif", "fi", "case", "esac", "for", "select", "while", "until",
        "do", "done", "in", "function", "time", "coproc",
    ];

    // Common commands to highlight
    let commands = [
        "cd", "ls", "grep", "find", "sed", "awk", "cat", "echo", "mkdir", "rm", "cp", "mv",
        "chmod", "chown", "sudo", "apt", "brew", "yum", "git", "docker", "curl", "wget", "ssh",
        "touch", "export", "source",
    ];

    // First, check if command is empty
    if cmd.trim().is_empty() {
        return result;
    }

    // State for tracking quotes
    let mut in_single_quotes = false;
    let mut in_double_quotes = false;
    let mut last_end = 0;

    // Track positions of words to highlight
    let mut words = Vec::new();
    let mut current_word_start = None;

    // Simple parser to identify words and quotes
    for (i, c) in cmd.char_indices() {
        match c {
            '\\' if i + 1 < cmd.len() => {
                // Skip the next character (escape sequence)
                continue;
            }
            '\'' if !in_double_quotes => {
                // Toggle single quotes
                in_single_quotes = !in_single_quotes;
            }
            '"' if !in_single_quotes => {
                // Toggle double quotes
                in_double_quotes = !in_double_quotes;
            }
            ' ' | '\t' | '\n' | ';' | '|' | '&' | '<' | '>' | '(' | ')'
                if !in_single_quotes && !in_double_quotes =>
            {
                // End of a word
                if let Some(start) = current_word_start {
                    words.push((start, i));
                    current_word_start = None;
                }
            }
            _ => {
                // Inside a word or starting a new one
                if current_word_start.is_none() && !c.is_whitespace() {
                    current_word_start = Some(i);
                }
            }
        }
    }

    // Add the last word if there is one
    if let Some(start) = current_word_start {
        words.push((start, cmd.len()));
    }

    // Now highlight the words based on type
    for (start, end) in words {
        let word = &cmd[start..end];
        let style = if start == 0
            || cmd[..start]
                .trim_end()
                .ends_with(|c| c == ';' || c == '|' || c == '&')
        {
            // Command position (first word or after ;, |, &)
            if commands.contains(&word) {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            }
        } else if keywords.contains(&word) {
            // Shell keywords
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD)
        } else if word.starts_with('$') {
            // Variables
            Style::default().fg(Color::Yellow)
        } else if word.starts_with('-') {
            // Command options
            Style::default().fg(Color::Cyan)
        } else if word.starts_with('"') && word.ends_with('"')
            || word.starts_with('\'') && word.ends_with('\'')
        {
            // Quoted strings
            Style::default().fg(Color::Yellow)
        } else {
            // Regular text
            Style::default().fg(Color::White)
        };

        // Add any text before this word with default style
        if start > last_end {
            result.push((
                Style::default().fg(Color::White),
                cmd[last_end..start].to_string(),
            ));
        }

        // Add the highlighted word
        result.push((style, word.to_string()));
        last_end = end;
    }

    // Add any remaining text
    if last_end < cmd.len() {
        result.push((
            Style::default().fg(Color::White),
            cmd[last_end..].to_string(),
        ));
    }

    result
}
