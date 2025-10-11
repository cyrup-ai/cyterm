use super::Component;
use crate::app::completion::BasicCompletionProvider;
use crate::{action::Action, config::Config};
use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

/// Full-screen completion management UI
pub struct CompletionManager {
    /// Config for styling
    config: Config,

    /// Visibility flag
    visible: bool,

    /// Current tab (Commands or Keywords)
    active_tab: Tab,

    /// Selected item index in current list
    selected_index: usize,

    /// Current dialog state (if any)
    dialog: Option<Dialog>,

    /// Reference to mutable completion provider
    command_provider: Rc<RefCell<BasicCompletionProvider>>,

    /// Original additional commands from config (for diff tracking)
    original_additional_commands: Vec<String>,

    /// Original additional keywords from config (for diff tracking)
    original_additional_keywords: Vec<String>,

    /// Runtime tracking: commands added this session
    added_commands: Vec<String>,

    /// Runtime tracking: commands removed this session
    removed_commands: Vec<String>,

    /// Runtime tracking: keywords added this session
    added_keywords: Vec<String>,

    /// Runtime tracking: keywords removed this session
    removed_keywords: Vec<String>,

    /// Cached categorized items (invalidated on mutations)
    cached_items: Option<Vec<CompletionItem>>,
}

#[derive(Debug, Clone, PartialEq)]
enum Tab {
    Commands,
    Keywords,
}

#[derive(Debug, Clone)]
enum Dialog {
    Add { input: String, tab: Tab },
    Save,
    Help,
    Error { message: String },
}

#[derive(Debug, Clone)]
enum CompletionItem {
    Category { name: String, count: usize },
    Command { name: String, source: ItemSource },
    Keyword { name: String, source: ItemSource },
}

#[derive(Debug, Clone, PartialEq)]
enum ItemSource {
    Internal, // Cannot be removed (/jobs, /logs, etc.)
    Profile,  // From selected profile (minimal, docker, git, etc.)
    Config,   // From config additional_commands/keywords
    Runtime,  // Added this session
}

impl CompletionManager {
    /// Built-in cyterm commands that cannot be removed
    const INTERNAL_COMMANDS: &'static [&'static str] = &[
        "/jobs", "/logs", "/repl", "/help", "/clear", "/quit", ":j", ":l", ":r", ":h", ":c", ":q",
    ];

    pub fn new(
        command_provider: Rc<RefCell<BasicCompletionProvider>>,
        original_additional_commands: Vec<String>,
        original_additional_keywords: Vec<String>,
    ) -> Self {
        Self {
            config: Config::default(),
            visible: false,
            active_tab: Tab::Commands,
            selected_index: 0,
            dialog: None,
            command_provider,
            original_additional_commands,
            original_additional_keywords,
            added_commands: Vec::new(),
            removed_commands: Vec::new(),
            added_keywords: Vec::new(),
            removed_keywords: Vec::new(),
            cached_items: None,
        }
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        if self.visible {
            // Reset state when opening
            self.selected_index = 0;
            self.dialog = None;
            // Invalidate cache to ensure fresh data
            self.cached_items = None;
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    fn has_unsaved_changes(&self) -> bool {
        !self.added_commands.is_empty()
            || !self.removed_commands.is_empty()
            || !self.added_keywords.is_empty()
            || !self.removed_keywords.is_empty()
    }

    fn get_current_items(&mut self) -> &[CompletionItem] {
        // Return cached items if valid
        if let Some(ref items) = self.cached_items {
            return items.as_slice();
        }

        // Safe borrow with graceful fallback
        let provider = match self.command_provider.try_borrow() {
            Ok(p) => p,
            Err(_) => {
                // Cannot borrow - cache empty slice and return
                self.cached_items = Some(Vec::new());
                return &[];
            }
        };

        // Calculate and cache items
        let items = match self.active_tab {
            Tab::Commands => self.categorize_commands(provider.list_commands()),
            Tab::Keywords => self.categorize_keywords(provider.list_keywords()),
        };

        self.cached_items = Some(items);
        // Safe: we just set cached_items to Some
        self.cached_items.as_deref().unwrap_or(&[])
    }

    fn categorize_commands(&self, commands: Vec<String>) -> Vec<CompletionItem> {
        let mut items = Vec::new();

        // Define Internal commands (cyterm builtins) - cannot be removed
        let internal: HashSet<String> = Self::INTERNAL_COMMANDS
            .iter()
            .map(|s| s.to_string())
            .collect();

        // Define common Shell commands - treated as profile items
        let shell: HashSet<String> = [
            "ls", "cd", "pwd", "echo", "cat", "grep", "find", "mkdir", "rm", "cp", "mv", "touch",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();

        // Get Profile commands by creating a temporary profile provider
        let profile_provider =
            BasicCompletionProvider::from_profile(&self.config.completion.profile);
        let profile_cmds: HashSet<String> = profile_provider.list_commands().into_iter().collect();

        // Categorize into buckets using filter + collect pattern
        let internal_cmds: Vec<String> = commands
            .iter()
            .filter(|c| internal.contains(*c))
            .cloned()
            .collect();

        let shell_cmds: Vec<String> = commands
            .iter()
            .filter(|c| shell.contains(*c))
            .cloned()
            .collect();

        // Additional = everything that's not Internal, Shell, or Profile
        let additional_cmds: Vec<String> = commands
            .iter()
            .filter(|c| !internal.contains(*c) && !shell.contains(*c) && !profile_cmds.contains(*c))
            .cloned()
            .collect();

        // Build categorized list with Category headers
        if !internal_cmds.is_empty() {
            items.push(CompletionItem::Category {
                name: "Internal".to_string(),
                count: internal_cmds.len(),
            });
            for cmd in internal_cmds {
                items.push(CompletionItem::Command {
                    name: cmd,
                    source: ItemSource::Internal,
                });
            }
        }

        if !shell_cmds.is_empty() {
            items.push(CompletionItem::Category {
                name: "Shell".to_string(),
                count: shell_cmds.len(),
            });
            for cmd in shell_cmds {
                items.push(CompletionItem::Command {
                    name: cmd,
                    source: ItemSource::Profile,
                });
            }
        }

        if !additional_cmds.is_empty() {
            items.push(CompletionItem::Category {
                name: "Additional".to_string(),
                count: additional_cmds.len(),
            });
            for cmd in additional_cmds {
                // Determine source: Runtime if in added_commands, otherwise Config
                let source = if self.added_commands.contains(&cmd) {
                    ItemSource::Runtime
                } else {
                    ItemSource::Config
                };
                items.push(CompletionItem::Command { name: cmd, source });
            }
        }

        items
    }

    fn categorize_keywords(&self, keywords: Vec<String>) -> Vec<CompletionItem> {
        let mut items = Vec::new();

        // Get Profile keywords by creating a temporary profile provider
        let profile_provider =
            BasicCompletionProvider::from_profile(&self.config.completion.profile);
        let profile_kws: HashSet<String> = profile_provider.list_keywords().into_iter().collect();

        // Separate profile and additional
        let profile_keywords: Vec<String> = keywords
            .iter()
            .filter(|k| profile_kws.contains(*k))
            .cloned()
            .collect();

        let additional_keywords: Vec<String> = keywords
            .iter()
            .filter(|k| !profile_kws.contains(*k))
            .cloned()
            .collect();

        // Build categorized list
        if !profile_keywords.is_empty() {
            items.push(CompletionItem::Category {
                name: format!("{} Keywords", self.config.completion.profile),
                count: profile_keywords.len(),
            });
            for kw in profile_keywords {
                items.push(CompletionItem::Keyword {
                    name: kw,
                    source: ItemSource::Profile,
                });
            }
        }

        if !additional_keywords.is_empty() {
            items.push(CompletionItem::Category {
                name: "Additional".to_string(),
                count: additional_keywords.len(),
            });
            for kw in additional_keywords {
                // Determine source: Runtime if in added_keywords, otherwise Config
                let source = if self.added_keywords.contains(&kw) {
                    ItemSource::Runtime
                } else {
                    ItemSource::Config
                };
                items.push(CompletionItem::Keyword { name: kw, source });
            }
        }

        items
    }

    /// Validates command/keyword name for safe JSON5 serialization
    ///
    /// Allowed: alphanumeric, underscore, hyphen, period, colon, slash
    /// Disallowed: spaces, quotes, brackets, backslashes, control chars
    ///
    /// Returns: Ok(()) if valid, Err(message) if invalid
    #[inline]
    fn validate_item_name(name: &str) -> Result<(), String> {
        if name.is_empty() {
            return Err("Name cannot be empty".to_string());
        }

        if name.len() > 64 {
            return Err("Name too long (max 64 characters)".to_string());
        }

        for ch in name.chars() {
            if !ch.is_alphanumeric()
                && ch != '_'
                && ch != '-'
                && ch != '.'
                && ch != ':'
                && ch != '/'
            {
                return Err(format!(
                    "Invalid character '{}': only letters, numbers, underscore, hyphen, period, colon, and slash allowed",
                    ch
                ));
            }
        }

        Ok(())
    }

    fn add_item(&mut self, name: String) {
        // Validate input for safe JSON5 serialization
        if let Err(error_msg) = Self::validate_item_name(&name) {
            self.dialog = Some(Dialog::Error { message: error_msg });
            return;
        }

        match self.active_tab {
            Tab::Commands => {
                // Safe mutable borrow with error handling
                let mut provider = match self.command_provider.try_borrow_mut() {
                    Ok(p) => p,
                    Err(_) => {
                        self.dialog = Some(Dialog::Error {
                            message: "Cannot add command: provider is busy".to_string(),
                        });
                        return;
                    }
                };
                provider.add_command(name.clone());
                // Track for save detection
                self.added_commands.push(name);
                // Invalidate cache - item list changed
                self.cached_items = None;
            }
            Tab::Keywords => {
                // Safe mutable borrow with error handling
                let mut provider = match self.command_provider.try_borrow_mut() {
                    Ok(p) => p,
                    Err(_) => {
                        self.dialog = Some(Dialog::Error {
                            message: "Cannot add keyword: provider is busy".to_string(),
                        });
                        return;
                    }
                };
                provider.add_keyword(name.clone());
                // Track for save detection
                self.added_keywords.push(name);
                // Invalidate cache - item list changed
                self.cached_items = None;
            }
        }
    }

    fn remove_selected(&mut self) {
        // Capture index before mutably borrowing self
        let selected_idx = self.selected_index;
        // Get current items to find selected
        let items = self.get_current_items();

        let item = match items.get(selected_idx) {
            Some(item) => item.clone(), // Clone to release borrow
            None => return,             // No selection or empty list
        };

        match item {
            CompletionItem::Category { .. } => {
                // Cannot remove category headers
                self.dialog = Some(Dialog::Error {
                    message: "Cannot remove categories".to_string(),
                });
            }
            CompletionItem::Command { name, source } => {
                // Prevent removing internal commands
                if matches!(source, ItemSource::Internal) {
                    self.dialog = Some(Dialog::Error {
                        message: "Cannot remove internal commands".to_string(),
                    });
                    return;
                }

                // Safe mutable borrow with error handling
                let mut provider = match self.command_provider.try_borrow_mut() {
                    Ok(p) => p,
                    Err(_) => {
                        self.dialog = Some(Dialog::Error {
                            message: "Cannot remove command: provider is busy".to_string(),
                        });
                        return;
                    }
                };
                if provider.remove_command(&name) {
                    // Track removal for save detection
                    self.removed_commands.push(name);
                    // Invalidate cache - item list changed
                    self.cached_items = None;
                }
            }
            CompletionItem::Keyword { name, .. } => {
                // Keywords can always be removed (no Internal keywords)
                let mut provider = match self.command_provider.try_borrow_mut() {
                    Ok(p) => p,
                    Err(_) => {
                        self.dialog = Some(Dialog::Error {
                            message: "Cannot remove keyword: provider is busy".to_string(),
                        });
                        return;
                    }
                };
                if provider.remove_keyword(&name) {
                    // Track removal for save detection
                    self.removed_keywords.push(name);
                    // Invalidate cache - item list changed
                    self.cached_items = None;
                }
            }
        }
    }

    /// Get only Additional commands (excludes Internal and Profile)
    ///
    /// This filters the provider's full command list to return ONLY items that should
    /// be persisted to config.json5 additional_commands array.
    ///
    /// Filtering logic:
    /// - Excludes Internal: Built-in cyterm commands (/jobs, /logs, etc.)
    /// - Excludes Profile: Commands from selected profile (docker, git, etc.)
    /// - Returns: Config + Runtime commands (everything else)
    fn get_additional_commands(&self) -> Vec<String> {
        use std::collections::HashSet;

        // Safe borrow with graceful fallback
        let provider = match self.command_provider.try_borrow() {
            Ok(p) => p,
            Err(_) => return Vec::new(), // Return empty on error
        };

        let all_commands = provider.list_commands();

        // Define Internal commands (same as categorize_commands logic)
        let internal: HashSet<String> = Self::INTERNAL_COMMANDS
            .iter()
            .map(|s| s.to_string())
            .collect();

        // Get Profile commands
        let profile_provider =
            BasicCompletionProvider::from_profile(&self.config.completion.profile);
        let profile_commands: HashSet<String> =
            profile_provider.list_commands().into_iter().collect();

        // Filter to only Additional
        all_commands
            .into_iter()
            .filter(|cmd| !internal.contains(cmd) && !profile_commands.contains(cmd))
            .collect()
    }

    /// Get only Additional keywords (excludes Profile)
    ///
    /// Keywords have no "Internal" category (no built-in keywords), so we only
    /// need to filter out Profile keywords.
    fn get_additional_keywords(&self) -> Vec<String> {
        use std::collections::HashSet;

        // Safe borrow with graceful fallback
        let provider = match self.command_provider.try_borrow() {
            Ok(p) => p,
            Err(_) => return Vec::new(), // Return empty on error
        };

        let all_keywords = provider.list_keywords();

        // Get Profile keywords
        let profile_provider =
            BasicCompletionProvider::from_profile(&self.config.completion.profile);
        let profile_keywords: HashSet<String> =
            profile_provider.list_keywords().into_iter().collect();

        // Filter to only Additional
        all_keywords
            .into_iter()
            .filter(|kw| !profile_keywords.contains(kw))
            .collect()
    }

    /// Detects indentation style from config content
    ///
    /// Searches for existing array formatting and extracts indent string.
    /// Returns detected indentation or "  " (2 spaces) as fallback.
    fn detect_indentation(content: &str) -> String {
        // Look for any array with items to detect indentation
        // Pattern: [ followed by newline, then whitespace, then quote
        let pattern = regex::Regex::new(r#"\[\s*\n(\s+)""#).unwrap();

        if let Some(captures) = pattern.captures(content) {
            if let Some(indent) = captures.get(1) {
                return indent.as_str().to_string();
            }
        }

        // Fallback: JSON5 standard 2-space indent
        "  ".to_string()
    }

    /// Save changes to config.json5 file
    ///
    /// Process:
    /// 1. Locate config.json5 using get_config_dir() from config.rs
    /// 2. Create backup (.json5.backup)
    /// 3. Read current file content as string
    /// 4. Use regex to replace additional_commands and additional_keywords arrays
    /// 5. Write modified content back to file
    ///
    /// Regex approach preserves:
    /// - Comments in config.json5
    /// - Formatting and indentation
    /// - All other config sections unchanged
    fn save_changes(&self) -> Result<(), String> {
        use regex::Regex;

        // Get config file path using existing helper from config.rs
        let config_path = crate::config::get_config_dir().join("config.json5");

        if !config_path.exists() {
            return Err(format!("Config file not found: {}", config_path.display()));
        }

        // Create backup before modifying
        let backup_path = config_path.with_extension("json5.backup");
        std::fs::copy(&config_path, &backup_path)
            .map_err(|e| format!("Failed to create backup: {}", e))?;

        // Read current config as raw string (preserves comments and formatting)
        let config_content = std::fs::read_to_string(&config_path)
            .map_err(|e| format!("Failed to read config: {}", e))?;

        // Get filtered Additional items (excludes Internal and Profile)
        let current_commands = self.get_additional_commands();
        let current_keywords = self.get_additional_keywords();

        // Start with original content
        let mut result = config_content;

        // Detect user's indentation style
        let indent = Self::detect_indentation(&result);
        let item_indent = format!("  {}", indent); // One level deeper

        // === UPDATE additional_commands ARRAY ===

        // Regex pattern explanation:
        // "additional_commands"  - Match the key literally
        // \s*:\s*                - Match colon with optional whitespace
        // \[                     - Match opening bracket
        // (?:[^"\[\]]|"[^"]*")*  - Match array content:
        //   [^"\[\]]             - Any char except quote or brackets
        //   OR "[^"]*"           - Quoted string (handles brackets inside quotes)
        // \]                     - Match closing bracket
        let commands_pattern =
            Regex::new(r#""additional_commands"\s*:\s*\[(?:[^"\[\]]|"[^"]*")*\]"#)
                .map_err(|e| format!("Regex error: {}", e))?;

        // Format as JSON5 array with detected indentation
        let commands_json = if current_commands.is_empty() {
            "[]".to_string()
        } else {
            format!(
                "[\n{}{}\n{}]",
                item_indent,
                current_commands
                    .iter()
                    .map(|c| format!(r#""{c}""#))
                    .collect::<Vec<_>>()
                    .join(&format!(",\n{}", item_indent)),
                indent
            )
        };

        // Replace in config content
        result = commands_pattern
            .replace(
                &result,
                format!(r#""additional_commands": {commands_json}"#),
            )
            .to_string();

        // === UPDATE additional_keywords ARRAY ===

        // Same robust pattern as commands - handles brackets in quoted strings
        let keywords_pattern =
            Regex::new(r#""additional_keywords"\s*:\s*\[(?:[^"\[\]]|"[^"]*")*\]"#)
                .map_err(|e| format!("Regex error: {}", e))?;

        // Use same indentation as commands (already detected)
        let keywords_json = if current_keywords.is_empty() {
            "[]".to_string()
        } else {
            format!(
                "[\n{}{}\n{}]",
                item_indent,
                current_keywords
                    .iter()
                    .map(|k| format!(r#""{k}""#))
                    .collect::<Vec<_>>()
                    .join(&format!(",\n{}", item_indent)),
                indent
            )
        };

        result = keywords_pattern
            .replace(
                &result,
                format!(r#""additional_keywords": {keywords_json}"#),
            )
            .to_string();

        // Write modified content back to file
        std::fs::write(&config_path, result)
            .map_err(|e| format!("Failed to write config: {}", e))?;

        Ok(())
    }

    fn draw_title_bar(&self, frame: &mut Frame, area: Rect) -> Result<()> {
        let title_text = format!(
            "Completion Manager{}[Ctrl-M to close]",
            " ".repeat(area.width.saturating_sub(40) as usize)
        );

        let title = Paragraph::new(title_text)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::Cyan)),
            )
            .style(
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            );

        frame.render_widget(title, area);
        Ok(())
    }

    fn draw_main_content(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Split into sidebar and main content
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(20), // Sidebar
                Constraint::Min(0),     // Main content
            ])
            .split(area);

        self.draw_sidebar(frame, chunks[0])?;
        self.draw_content_area(frame, chunks[1])?;

        Ok(())
    }

    fn draw_sidebar(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Split sidebar into sections
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(10), // Profile section
                Constraint::Length(7),  // Actions section
                Constraint::Min(0),     // Stats section
            ])
            .split(area);

        // Profile section
        let profiles = [
            "default", "minimal", "docker", "git", "rust", "python", "custom",
        ];
        let profile_items: Vec<String> = profiles
            .iter()
            .map(|p| {
                let marker = if self.config.completion.profile == *p {
                    "●"
                } else {
                    "○"
                };
                format!("{} {}", marker, p)
            })
            .collect();

        let profile_list = Paragraph::new(profile_items.join("\n"))
            .block(Block::default().borders(Borders::ALL).title("PROFILE"))
            .style(Style::default().fg(Color::White));

        frame.render_widget(profile_list, chunks[0]);

        // Actions section
        let actions_text = "[a] Add\n[r] Remove\n[s] Save\n[?] Help";
        let actions = Paragraph::new(actions_text)
            .block(Block::default().borders(Borders::ALL).title("ACTIONS"))
            .style(Style::default().fg(Color::Yellow));

        frame.render_widget(actions, chunks[1]);

        // Stats section
        let items = self.get_current_items();
        let total = items
            .iter()
            .filter(|i| !matches!(i, CompletionItem::Category { .. }))
            .count();

        let runtime_additions = match self.active_tab {
            Tab::Commands => self.added_commands.len(),
            Tab::Keywords => self.added_keywords.len(),
        };

        let stats_text = format!(
            "Total: {}\nRuntime: +{}\nConfig: {}\nProfile: {}",
            total,
            runtime_additions,
            match self.active_tab {
                Tab::Commands => self.original_additional_commands.len(),
                Tab::Keywords => self.original_additional_keywords.len(),
            },
            total
                .saturating_sub(runtime_additions)
                .saturating_sub(match self.active_tab {
                    Tab::Commands => self.original_additional_commands.len(),
                    Tab::Keywords => self.original_additional_keywords.len(),
                })
        );

        let stats = Paragraph::new(stats_text)
            .block(Block::default().borders(Borders::ALL).title("STATS"))
            .style(Style::default().fg(Color::Green));

        frame.render_widget(stats, chunks[2]);

        Ok(())
    }

    fn draw_content_area(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Split into tabs, list, and preview
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),      // Tab bar
                Constraint::Percentage(60), // Items list
                Constraint::Min(0),         // Preview
            ])
            .split(area);

        self.draw_tabs(frame, chunks[0])?;
        self.draw_items_list(frame, chunks[1])?;
        self.draw_preview(frame, chunks[2])?;

        Ok(())
    }

    fn draw_tabs(&self, frame: &mut Frame, area: Rect) -> Result<()> {
        let tabs_text = match self.active_tab {
            Tab::Commands => " COMMANDS | Keywords     [Tab: Switch]",
            Tab::Keywords => " Commands | KEYWORDS     [Tab: Switch]",
        };

        let tabs = Paragraph::new(tabs_text)
            .style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
            .alignment(Alignment::Left);

        frame.render_widget(tabs, area);
        Ok(())
    }

    fn draw_items_list(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Capture index before mutably borrowing self
        let selected_idx = self.selected_index;
        let items = self.get_current_items();

        let list_items: Vec<ListItem> = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let (content, style) = match item {
                    CompletionItem::Category { name, count } => {
                        let content = format!("{} ({})", name, count);
                        let style = Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD);
                        (content, style)
                    }
                    CompletionItem::Command { name, source }
                    | CompletionItem::Keyword { name, source } => {
                        let prefix = if i == selected_idx { "> " } else { "  " };
                        let suffix = if matches!(source, ItemSource::Runtime) {
                            " ★"
                        } else {
                            ""
                        };
                        let content = format!("{}{}{}", prefix, name, suffix);

                        let style = if i == selected_idx {
                            Style::default().fg(Color::Black).bg(Color::White)
                        } else {
                            match source {
                                ItemSource::Runtime => Style::default().fg(Color::Green),
                                ItemSource::Config => Style::default().fg(Color::Cyan),
                                _ => Style::default().fg(Color::White),
                            }
                        };
                        (content, style)
                    }
                };

                ListItem::new(content).style(style)
            })
            .collect();

        let non_category_count = items
            .iter()
            .filter(|i| !matches!(i, CompletionItem::Category { .. }))
            .count();

        let title = format!(
            "{} ({})",
            match self.active_tab {
                Tab::Commands => "COMMANDS",
                Tab::Keywords => "KEYWORDS",
            },
            non_category_count
        );

        let list = List::new(list_items).block(Block::default().borders(Borders::ALL).title(title));

        frame.render_widget(list, area);
        Ok(())
    }

    fn draw_preview(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Capture values before mutably borrowing self
        let selected_idx = self.selected_index;
        let profile = self.config.completion.profile.clone();
        let items = self.get_current_items();

        let preview_text = if let Some(item) = items.get(selected_idx) {
            match item {
                CompletionItem::Command { name, source } => {
                    let source_text = match source {
                        ItemSource::Internal => "Internal (cyterm)".to_string(),
                        ItemSource::Profile => {
                            format!("Profile ({})", profile)
                        }
                        ItemSource::Config => "Config (additional_commands)".to_string(),
                        ItemSource::Runtime => "Runtime (added this session)".to_string(),
                    };

                    let prefix = name.chars().take(2).collect::<String>();
                    format!(
                        "Command: {}\nSource: {}\n\nTry it: Type '{}' + Tab\n  Result: {} █",
                        name, source_text, prefix, name
                    )
                }
                CompletionItem::Keyword { name, source } => {
                    let source_text = match source {
                        ItemSource::Profile => {
                            format!("Profile ({})", profile)
                        }
                        ItemSource::Config => "Config (additional_keywords)".to_string(),
                        ItemSource::Runtime => "Runtime (added this session)".to_string(),
                        _ => "Unknown".to_string(),
                    };

                    let kw_type = if [
                        "fn", "let", "mut", "const", "struct", "enum", "impl", "trait",
                    ]
                    .contains(&name.as_str())
                    {
                        "Language keyword"
                    } else if ["build", "run", "test", "check", "add"].contains(&name.as_str()) {
                        "Tool subcommand"
                    } else {
                        "Custom keyword"
                    };

                    format!(
                        "Keyword: {}\nSource: {}\nType: {}",
                        name, source_text, kw_type
                    )
                }
                CompletionItem::Category { name, count } => {
                    format!("Category: {}\nItems: {}", name, count)
                }
            }
        } else {
            "No item selected".to_string()
        };

        let preview = Paragraph::new(preview_text)
            .block(Block::default().borders(Borders::ALL).title("PREVIEW"))
            .style(Style::default().fg(Color::White))
            .wrap(Wrap { trim: true });

        frame.render_widget(preview, area);
        Ok(())
    }

    fn draw_status_bar(&self, frame: &mut Frame, area: Rect) -> Result<()> {
        let status_text = if self.has_unsaved_changes() {
            let change_count = self.added_commands.len()
                + self.removed_commands.len()
                + self.added_keywords.len()
                + self.removed_keywords.len();
            format!(
                " Status: {} unsaved changes | ? Help | a Add | r Remove | s Save | Ctrl-M Close",
                change_count
            )
        } else {
            " Status: Ready | ? Help | a Add | r Remove | s Save | Ctrl-M Close".to_string()
        };

        let status_style = if self.has_unsaved_changes() {
            Style::default().fg(Color::Black).bg(Color::Yellow)
        } else {
            Style::default().fg(Color::Black).bg(Color::White)
        };

        let status = Paragraph::new(status_text).style(status_style);
        frame.render_widget(status, area);
        Ok(())
    }

    fn draw_dialog(&self, frame: &mut Frame, area: Rect, dialog: &Dialog) -> Result<()> {
        let dialog_area = centered_rect(50, 30, area);
        frame.render_widget(Clear, dialog_area);

        match dialog {
            Dialog::Add { input, tab } => {
                let title = match tab {
                    Tab::Commands => "Add Command",
                    Tab::Keywords => "Add Keyword",
                };

                let item_type = match tab {
                    Tab::Commands => "Command",
                    Tab::Keywords => "Keyword",
                };

                let validation = if input.is_empty() {
                    "⚠ Name required"
                } else if input.contains(' ') {
                    "✗ Cannot contain spaces"
                } else {
                    "✓ Valid name"
                };

                let content = format!(
                    "{} name:\n┌─────────────────────────┐\n│ {}█{}\n└─────────────────────────┘\n\n{}\n\n[Enter] Add  [Esc] Cancel",
                    item_type,
                    input,
                    " ".repeat(24_usize.saturating_sub(input.len())),
                    validation
                );

                let dialog_widget = Paragraph::new(content)
                    .block(Block::default().borders(Borders::ALL).title(title))
                    .style(Style::default().fg(Color::White))
                    .alignment(Alignment::Left);

                frame.render_widget(dialog_widget, dialog_area);
            }
            Dialog::Save => {
                let content = format!(
                    "You have unsaved changes:\n  • Added {} commands\n  • Removed {} commands\n  • Added {} keywords\n  • Removed {} keywords\n\nSave to config file?\n\n[y] Yes  [n] No  [Esc] Cancel",
                    self.added_commands.len(),
                    self.removed_commands.len(),
                    self.added_keywords.len(),
                    self.removed_keywords.len()
                );

                let dialog_widget = Paragraph::new(content)
                    .block(Block::default().borders(Borders::ALL).title("Save Changes"))
                    .style(Style::default().fg(Color::White))
                    .alignment(Alignment::Left);

                frame.render_widget(dialog_widget, dialog_area);
            }
            Dialog::Help => {
                let content = "NAVIGATION\n  Up/Down  - Navigate items\n  Tab      - Switch tabs\n  Enter    - Select item\n  Ctrl-M   - Close manager\n  Esc      - Close dialog\n\nACTIONS\n  a        - Add command/keyword\n  r        - Remove selected\n  s        - Save changes\n  ?        - Toggle this help\n\n[Any key to close]";

                let dialog_widget = Paragraph::new(content)
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title("Completion Manager Help"),
                    )
                    .style(Style::default().fg(Color::White))
                    .alignment(Alignment::Left);

                frame.render_widget(dialog_widget, dialog_area);
            }
            Dialog::Error { message } => {
                let content = format!("ERROR\n\n{}\n\n[Any key to close]", message);

                let dialog_widget = Paragraph::new(content)
                    .block(
                        Block::default()
                            .borders(Borders::ALL)
                            .title("Error")
                            .border_style(Style::default().fg(Color::Red)),
                    )
                    .style(Style::default().fg(Color::Red))
                    .alignment(Alignment::Left);

                frame.render_widget(dialog_widget, dialog_area);
            }
        }

        Ok(())
    }
}

impl Component for CompletionManager {
    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        if !self.visible {
            // Listen for toggle even when hidden
            if matches!(action, Action::ToggleCompletionManager) {
                self.toggle();
            }
            return Ok(None);
        }

        // Handle dialog input first
        if let Some(dialog) = &mut self.dialog {
            match dialog {
                Dialog::Add { input, .. } => {
                    match action {
                        Action::InsertChar(c) => {
                            input.push(c);
                            return Ok(None);
                        }
                        Action::Backspace => {
                            input.pop();
                            return Ok(None);
                        }
                        Action::ExecuteCommand => {
                            // Clone input before dropping dialog borrow
                            let input_value = input.clone();
                            // Drop the dialog borrow by setting to None
                            self.dialog = None;
                            // Now we can call add_item with exclusive access
                            if !input_value.is_empty() {
                                self.add_item(input_value);
                            }
                            return Ok(None);
                        }
                        Action::Quit | Action::Help => {
                            // Esc or ? closes dialog
                            self.dialog = None;
                            return Ok(None);
                        }
                        _ => return Ok(None),
                    }
                }
                Dialog::Save => {
                    match action {
                        Action::InsertChar('y') | Action::InsertChar('Y') => {
                            if let Err(e) = self.save_changes() {
                                self.dialog = Some(Dialog::Error { message: e });
                            } else {
                                self.dialog = None;
                                // Reset tracking
                                self.added_commands.clear();
                                self.removed_commands.clear();
                                self.added_keywords.clear();
                                self.removed_keywords.clear();
                            }
                            return Ok(None);
                        }
                        Action::InsertChar('n') | Action::InsertChar('N') => {
                            self.dialog = None;
                            return Ok(None);
                        }
                        Action::Quit | Action::Help => {
                            // Esc cancels
                            self.dialog = None;
                            return Ok(None);
                        }
                        _ => return Ok(None),
                    }
                }
                Dialog::Help | Dialog::Error { .. } => {
                    // Any action closes help/error dialogs
                    if !matches!(action, Action::Tick | Action::Render) {
                        self.dialog = None;
                    }
                    return Ok(None);
                }
            }
        }

        // Handle main UI actions
        match action {
            Action::ToggleCompletionManager | Action::Quit => {
                if self.has_unsaved_changes() {
                    self.dialog = Some(Dialog::Save);
                } else {
                    self.visible = false;
                }
            }
            Action::ToggleTab => {
                self.active_tab = match self.active_tab {
                    Tab::Commands => Tab::Keywords,
                    Tab::Keywords => Tab::Commands,
                };
                self.selected_index = 0;
            }
            Action::CursorUp | Action::JobPrev => {
                if self.selected_index > 0 {
                    self.selected_index -= 1;
                }
            }
            Action::CursorDown | Action::JobNext => {
                let items = self.get_current_items();
                let items_len = items.len();
                if self.selected_index < items_len.saturating_sub(1) {
                    self.selected_index += 1;
                }
            }
            Action::InsertChar('a') => {
                self.dialog = Some(Dialog::Add {
                    input: String::new(),
                    tab: self.active_tab.clone(),
                });
            }
            Action::InsertChar('r') => {
                self.remove_selected();
            }
            Action::InsertChar('s') => {
                if self.has_unsaved_changes() {
                    self.dialog = Some(Dialog::Save);
                } else {
                    self.dialog = Some(Dialog::Error {
                        message: "No changes to save".to_string(),
                    });
                }
            }
            Action::InsertChar('?') | Action::Help => {
                self.dialog = Some(Dialog::Help);
            }
            Action::InsertChar('q') => {
                if self.has_unsaved_changes() {
                    self.dialog = Some(Dialog::Save);
                } else {
                    self.visible = false;
                }
            }
            _ => {}
        }

        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        if !self.visible {
            return Ok(());
        }

        // Full-screen takeover
        frame.render_widget(Clear, area);

        // Main layout: Title bar + Content + Status bar
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Title bar
                Constraint::Min(0),    // Content
                Constraint::Length(1), // Status bar
            ])
            .split(area);

        // Render components
        self.draw_title_bar(frame, chunks[0])?;
        self.draw_main_content(frame, chunks[1])?;
        self.draw_status_bar(frame, chunks[2])?;

        // Render dialog on top if present
        if let Some(dialog) = &self.dialog {
            self.draw_dialog(frame, area, dialog)?;
        }

        Ok(())
    }

    crate::impl_component_as_any!(CompletionManager);
}

/// Helper function to create a centered rect
fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
