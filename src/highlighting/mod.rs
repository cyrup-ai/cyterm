use crate::ui::DraculaTheme;
use ratatui::style::{Color, Modifier, Style};
use syntect::{
    highlighting::{Style as SyntectStyle, ThemeSet},
    parsing::{SyntaxReference, SyntaxSet},
};

static SYNTAXES: std::sync::OnceLock<SyntaxSet> = std::sync::OnceLock::new();
static THEMES: std::sync::OnceLock<ThemeSet> = std::sync::OnceLock::new();

/// Get syntax set with bundled syntaxes
pub fn get_syntax_set() -> &'static SyntaxSet {
    SYNTAXES.get_or_init(|| SyntaxSet::load_defaults_newlines())
}

/// Get theme set with bundled themes
pub fn get_theme_set() -> &'static ThemeSet {
    THEMES.get_or_init(ThemeSet::load_defaults)
}

/// Get syntax for a given filename
pub fn get_syntax_for_file(filename: &str) -> Option<&'static SyntaxReference> {
    get_syntax_set().find_syntax_for_file(filename).ok()?
}

/// Convert a syntect style to a ratatui style
pub fn convert_style(style: &SyntectStyle) -> Style {
    let foreground = Color::Rgb(style.foreground.r, style.foreground.g, style.foreground.b);
    let background = if style.background.a > 0 {
        Color::Rgb(style.background.r, style.background.g, style.background.b)
    } else {
        Color::Reset
    };

    let mut style_builder = Style::default().fg(foreground).bg(background);

    if style
        .font_style
        .contains(syntect::highlighting::FontStyle::BOLD)
    {
        style_builder = style_builder.add_modifier(Modifier::BOLD);
    }
    if style
        .font_style
        .contains(syntect::highlighting::FontStyle::ITALIC)
    {
        style_builder = style_builder.add_modifier(Modifier::ITALIC);
    }
    if style
        .font_style
        .contains(syntect::highlighting::FontStyle::UNDERLINE)
    {
        style_builder = style_builder.add_modifier(Modifier::UNDERLINED);
    }

    style_builder
}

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
                    .fg(DraculaTheme::CYAN)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(DraculaTheme::GREEN)
                    .add_modifier(Modifier::BOLD)
            }
        } else if keywords.contains(&word) {
            // Shell keywords
            Style::default()
                .fg(DraculaTheme::PURPLE)
                .add_modifier(Modifier::BOLD)
        } else if word.starts_with('$') {
            // Variables
            Style::default().fg(DraculaTheme::YELLOW)
        } else if word.starts_with('-') {
            // Command options
            Style::default().fg(DraculaTheme::CYAN)
        } else if word.starts_with('"') && word.ends_with('"')
            || word.starts_with('\'') && word.ends_with('\'')
        {
            // Quoted strings
            Style::default().fg(DraculaTheme::YELLOW)
        } else {
            // Regular text
            Style::default().fg(DraculaTheme::FOREGROUND)
        };

        // Add any text before this word with default style
        if start > last_end {
            result.push((
                Style::default().fg(DraculaTheme::FOREGROUND),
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
            Style::default().fg(DraculaTheme::FOREGROUND),
            cmd[last_end..].to_string(),
        ));
    }

    result
}

/// Apply syntax highlighting to text
pub fn highlight_text(
    text: &str,
    syntax: Option<&SyntaxReference>,
) -> Option<Vec<Vec<(Style, String)>>> {
    // Early return if no syntax is provided
    let syntax = syntax?;

    // Get necessary components for syntax highlighting
    let syntax_set = get_syntax_set();
    let theme_set = get_theme_set();
    let theme = &theme_set.themes["base16-ocean.dark"];

    // Create a syntax highlighter
    let mut h = syntect::easy::HighlightLines::new(syntax, theme);

    // Split the text into lines
    let lines: Vec<&str> = text.lines().collect();

    // Create a vector to hold the highlighted text
    let mut result = Vec::with_capacity(lines.len());

    // Highlight each line
    for line in lines {
        // Skip highlighting for empty lines
        if line.is_empty() {
            result.push(vec![(Style::default(), String::new())]);
            continue;
        }

        // Highlight the line
        match h.highlight_line(line, syntax_set) {
            Ok(ranges) => {
                // Convert syntect styles to ratatui styles
                let styled: Vec<(Style, String)> = ranges
                    .into_iter()
                    .map(|(style, text)| (convert_style(&style), text.to_string()))
                    .collect();

                result.push(styled);
            }
            Err(_) => {
                // Fall back to unstyled text on error
                result.push(vec![(Style::default(), line.to_string())]);
            }
        }
    }

    Some(result)
}
