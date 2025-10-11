use std::collections::HashSet;

use crate::types::Completions;

/// CompletionProvider trait for implementing different completion strategies
pub trait CompletionProvider {
    /// Generate completions based on the current input
    fn generate_completions(&self, input: &str) -> Completions;
}

/// Simple completion provider for commands and common keywords
pub struct BasicCompletionProvider {
    commands: HashSet<String>,
    keywords: HashSet<String>,
}

impl Default for BasicCompletionProvider {
    fn default() -> Self {
        let mut commands = HashSet::new();
        // Add basic commands
        commands.insert("help".to_string());
        commands.insert("exit".to_string());
        commands.insert("quit".to_string());
        commands.insert("clear".to_string());
        commands.insert("run".to_string());
        commands.insert("build".to_string());
        commands.insert("test".to_string());
        commands.insert("list".to_string());
        commands.insert("info".to_string());
        commands.insert("status".to_string());

        let mut keywords = HashSet::new();
        // Add some common programming keywords for various languages
        // Rust keywords
        keywords.insert("fn".to_string());
        keywords.insert("let".to_string());
        keywords.insert("mut".to_string());
        keywords.insert("const".to_string());
        keywords.insert("static".to_string());
        keywords.insert("pub".to_string());
        keywords.insert("struct".to_string());
        keywords.insert("enum".to_string());
        keywords.insert("impl".to_string());
        keywords.insert("trait".to_string());
        keywords.insert("match".to_string());
        keywords.insert("if".to_string());
        keywords.insert("else".to_string());
        keywords.insert("for".to_string());
        keywords.insert("while".to_string());
        keywords.insert("loop".to_string());
        
        Self { commands, keywords }
    }
}

impl BasicCompletionProvider {
    /// Create a new completion provider with custom commands
    pub fn new(commands: Vec<String>) -> Self {
        let mut provider = Self::default();
        for cmd in commands {
            provider.commands.insert(cmd);
        }
        provider
    }

    /// Add a custom command to the completion provider
    pub fn add_command(&mut self, command: String) {
        self.commands.insert(command);
    }

    /// Add a custom keyword to the completion provider
    pub fn add_keyword(&mut self, keyword: String) {
        self.keywords.insert(keyword);
    }
}

impl CompletionProvider for BasicCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let trimmed = input.trim();
        
        // Early return for empty input
        if trimmed.is_empty() {
            return generate_empty_completions();
        }

        // Try to complete commands first (if it starts with a letter)
        if trimmed.chars().next().map_or(false, |c| c.is_alphabetic()) {
            let command_completions: Vec<String> = self.commands
                .iter()
                .filter(|cmd| cmd.starts_with(trimmed))
                .cloned()
                .collect();
            
            if !command_completions.is_empty() {
                return Completions {
                    items: command_completions,
                    selected: 0,
                };
            }
        }
        
        // If no command completions were found, try keyword completions
        let keyword_completions: Vec<String> = self.keywords
            .iter()
            .filter(|kw| kw.starts_with(trimmed))
            .cloned()
            .collect();
        
        if !keyword_completions.is_empty() {
            return Completions {
                items: keyword_completions,
                selected: 0,
            };
        }
        
        // If no completions were found, return empty completions
        generate_empty_completions()
    }
}

/// Generate empty completions (no results)
pub fn generate_empty_completions() -> Completions {
    Completions {
        items: Vec::new(),
        selected: 0,
    }
}

/// Context-aware completion provider that analyzes the current content
/// to provide more relevant completions
pub struct ContextAwareCompletionProvider {
    base_provider: BasicCompletionProvider,
}

impl Default for ContextAwareCompletionProvider {
    fn default() -> Self {
        Self {
            base_provider: BasicCompletionProvider::default(),
        }
    }
}

impl ContextAwareCompletionProvider {
    /// Create a new context-aware completion provider
    pub fn new(commands: Vec<String>) -> Self {
        Self {
            base_provider: BasicCompletionProvider::new(commands),
        }
    }
    
    /// Extract context from the current content to provide better completions
    fn analyze_context(&self, content: &[String], cursor_y: usize, cursor_x: usize) -> Vec<String> {
        let mut context_completions = Vec::new();
        
        // Check for variable names in the content
        let var_pattern = r"\b(let|const|var)\s+([a-zA-Z_][a-zA-Z0-9_]*)\b";
        let re = regex::Regex::new(var_pattern).unwrap();
        
        for line in content {
            for cap in re.captures_iter(line) {
                if let Some(var_name) = cap.get(2) {
                    context_completions.push(var_name.as_str().to_string());
                }
            }
        }
        
        context_completions
    }
}

impl CompletionProvider for ContextAwareCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        // First try the base provider
        let base_completions = self.base_provider.generate_completions(input);
        
        if !base_completions.items.is_empty() {
            return base_completions;
        }
        
        // If no completions were found, return empty completions
        generate_empty_completions()
    }
}

/// Configure completions for a textarea prompt by analyzing the current content
/// and offering context-aware completions
pub fn configure_completions(content: &[String], cursor_y: usize, cursor_x: usize) -> Completions {
    // For demo purposes, just create some basic completions
    let provider = BasicCompletionProvider::default();
    
    if content.is_empty() || cursor_y >= content.len() {
        return generate_empty_completions();
    }
    
    // Get the current line text up to the cursor position
    let current_line = &content[cursor_y];
    let input = if cursor_x <= current_line.len() {
        &current_line[..cursor_x]
    } else {
        current_line
    };
    
    // Find the last word being typed
    let last_word = input.split(|c: char| !c.is_alphanumeric() && c != '_')
        .last()
        .unwrap_or("");
    
    provider.generate_completions(last_word)
}
