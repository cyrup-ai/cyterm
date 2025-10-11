use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::types::Completions;

/// Trait for pluggable completion strategies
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

        // Cyterm internal commands (slash commands)
        commands.insert("/jobs".to_string());
        commands.insert("/logs".to_string());
        commands.insert("/repl".to_string());
        commands.insert("/help".to_string());
        commands.insert("/clear".to_string());
        commands.insert("/quit".to_string());

        // Colon shortcuts
        commands.insert(":j".to_string());
        commands.insert(":l".to_string());
        commands.insert(":r".to_string());
        commands.insert(":h".to_string());
        commands.insert(":c".to_string());
        commands.insert(":q".to_string());

        let mut keywords = HashSet::new();

        // Common shell commands
        keywords.insert("ls".to_string());
        keywords.insert("cd".to_string());
        keywords.insert("pwd".to_string());
        keywords.insert("echo".to_string());
        keywords.insert("cat".to_string());
        keywords.insert("grep".to_string());
        keywords.insert("find".to_string());
        keywords.insert("mkdir".to_string());
        keywords.insert("rm".to_string());
        keywords.insert("cp".to_string());
        keywords.insert("mv".to_string());
        keywords.insert("touch".to_string());

        // Rust keywords (for code snippets)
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
        keywords.insert("return".to_string());
        keywords.insert("use".to_string());
        keywords.insert("mod".to_string());
        keywords.insert("crate".to_string());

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

    /// Remove a command from the completion provider
    pub fn remove_command(&mut self, command: &str) -> bool {
        self.commands.remove(command)
    }

    /// Remove a keyword from the completion provider
    pub fn remove_keyword(&mut self, keyword: &str) -> bool {
        self.keywords.remove(keyword)
    }

    /// Get all active commands (sorted)
    pub fn list_commands(&self) -> Vec<String> {
        let mut cmds: Vec<String> = self.commands.iter().cloned().collect();
        cmds.sort_unstable();
        cmds
    }

    /// Get all active keywords (sorted)
    pub fn list_keywords(&self) -> Vec<String> {
        let mut kws: Vec<String> = self.keywords.iter().cloned().collect();
        kws.sort_unstable();
        kws
    }

    /// Create provider from a profile name
    pub fn from_profile(profile: &str) -> Self {
        match profile {
            "minimal" => Self::minimal_profile(),
            "docker" => Self::docker_profile(),
            "git" => Self::git_profile(),
            "rust" => Self::rust_profile(),
            "python" => Self::python_profile(),
            "default" | _ => Self::default(),
        }
    }

    /// Minimal profile - only cyterm internal commands
    fn minimal_profile() -> Self {
        let mut commands = HashSet::new();

        // Cyterm internal commands only
        commands.insert("/jobs".to_string());
        commands.insert("/logs".to_string());
        commands.insert("/repl".to_string());
        commands.insert("/help".to_string());
        commands.insert("/clear".to_string());
        commands.insert("/quit".to_string());
        commands.insert(":j".to_string());
        commands.insert(":l".to_string());
        commands.insert(":r".to_string());
        commands.insert(":h".to_string());
        commands.insert(":c".to_string());
        commands.insert(":q".to_string());

        Self {
            commands,
            keywords: HashSet::new(),
        }
    }

    /// Docker profile - container and orchestration tools
    fn docker_profile() -> Self {
        let mut provider = Self::minimal_profile();

        // Docker ecosystem commands
        let docker_commands = [
            "docker",
            "docker-compose",
            "kubectl",
            "helm",
            "k9s",
            "podman",
            "containerd",
            "crictl",
            "minikube",
            "kind",
        ];
        for cmd in docker_commands {
            provider.commands.insert(cmd.to_string());
        }

        // Docker subcommands and keywords
        let docker_keywords = [
            "run", "build", "push", "pull", "exec", "logs", "ps", "images", "volume", "network",
            "compose", "up", "down", "start", "stop", "restart", "rm", "rmi", "inspect",
        ];
        for kw in docker_keywords {
            provider.keywords.insert(kw.to_string());
        }

        provider
    }

    /// Git profile - version control tools
    fn git_profile() -> Self {
        let mut provider = Self::minimal_profile();

        // Git ecosystem commands
        let git_commands = ["git", "gh", "glab", "tig", "gitk", "diff", "lazygit"];
        for cmd in git_commands {
            provider.commands.insert(cmd.to_string());
        }

        // Git subcommands and keywords
        let git_keywords = [
            "commit",
            "push",
            "pull",
            "branch",
            "checkout",
            "merge",
            "rebase",
            "stash",
            "status",
            "log",
            "diff",
            "add",
            "reset",
            "fetch",
            "clone",
            "init",
            "remote",
            "tag",
            "cherry-pick",
        ];
        for kw in git_keywords {
            provider.keywords.insert(kw.to_string());
        }

        provider
    }

    /// Rust profile - rust development tools and keywords
    fn rust_profile() -> Self {
        let mut provider = Self::minimal_profile();

        // Rust toolchain commands
        let rust_commands = [
            "cargo",
            "rustc",
            "rustfmt",
            "clippy",
            "rustup",
            "rustdoc",
            "rust-analyzer",
            "rustfix",
        ];
        for cmd in rust_commands {
            provider.commands.insert(cmd.to_string());
        }

        // Rust keywords and common cargo subcommands
        let rust_keywords = [
            "fn", "let", "mut", "const", "static", "pub", "struct", "enum", "impl", "trait",
            "match", "if", "else", "for", "while", "loop", "return", "use", "mod", "crate",
            "async", "await", "type", "where", "self", "Self", "super",
            // Cargo subcommands
            "build", "run", "test", "check", "clean", "doc", "new", "init", "add", "remove",
            "update", "publish",
        ];
        for kw in rust_keywords {
            provider.keywords.insert(kw.to_string());
        }

        provider
    }

    /// Python profile - python development tools and keywords
    fn python_profile() -> Self {
        let mut provider = Self::minimal_profile();

        // Python ecosystem commands
        let python_commands = [
            "python", "python3", "pip", "pip3", "pytest", "black", "mypy", "pylint", "flake8",
            "poetry", "pipenv",
        ];
        for cmd in python_commands {
            provider.commands.insert(cmd.to_string());
        }

        // Python keywords
        let python_keywords = [
            "def", "class", "import", "from", "return", "yield", "async", "await", "with", "as",
            "if", "elif", "else", "for", "while", "try", "except", "finally", "lambda", "pass",
            "break", "continue", "global", "nonlocal", "assert",
        ];
        for kw in python_keywords {
            provider.keywords.insert(kw.to_string());
        }

        provider
    }
}

impl CompletionProvider for BasicCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let trimmed = input.trim();

        // Early return for empty input
        if trimmed.is_empty() {
            return Completions::default();
        }

        // Try to complete commands first (if it starts with a letter, slash, or colon)
        if trimmed
            .chars()
            .next()
            .map_or(false, |c| c.is_alphabetic() || c == '/' || c == ':')
        {
            let command_completions: Vec<String> = self
                .commands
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
        let keyword_completions: Vec<String> = self
            .keywords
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
        Completions::default()
    }
}

/// File system completion provider for path completion
pub struct FileSystemCompletionProvider {
    base_path: std::path::PathBuf,
}

impl Default for FileSystemCompletionProvider {
    fn default() -> Self {
        Self {
            base_path: std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")),
        }
    }
}

impl FileSystemCompletionProvider {
    /// Create a new file system completion provider with a custom base path
    pub fn new(base_path: std::path::PathBuf) -> Self {
        Self { base_path }
    }
}

impl CompletionProvider for FileSystemCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let trimmed = input.trim();

        if trimmed.is_empty() {
            return Completions::default();
        }

        let mut candidates = Vec::new();

        // Determine the directory to search and the prefix to match
        let (search_dir, prefix) = if trimmed.contains('/') {
            let path = std::path::Path::new(trimmed);
            let dir = path.parent().unwrap_or(std::path::Path::new("."));
            let prefix = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            (dir.to_path_buf(), prefix.to_string())
        } else {
            (self.base_path.clone(), trimmed.to_string())
        };

        // Read directory and collect matching entries
        if let Ok(entries) = std::fs::read_dir(&search_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.starts_with(&prefix) {
                        let mut path = if search_dir == std::path::Path::new(".") {
                            name.to_string()
                        } else {
                            format!("{}/{}", search_dir.display(), name)
                        };

                        // Add trailing slash for directories
                        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                            path.push('/');
                        }

                        candidates.push(path);
                    }
                }
            }
        }

        Completions {
            items: candidates,
            selected: 0,
        }
    }
}

/// Composite completion provider that combines multiple providers
pub struct CompositeCompletionProvider {
    providers: Vec<Box<dyn CompletionProvider>>,
}

impl CompositeCompletionProvider {
    /// Create a new composite completion provider
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    /// Add a provider to the composite
    pub fn add_provider(&mut self, provider: Box<dyn CompletionProvider>) {
        self.providers.push(provider);
    }
}

impl Default for CompositeCompletionProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl CompletionProvider for CompositeCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        let mut all_candidates = Vec::new();

        // Collect completions from all providers
        for provider in &self.providers {
            let completions = provider.generate_completions(input);
            all_candidates.extend(completions.items);
        }

        // Deduplicate and sort
        all_candidates.sort();
        all_candidates.dedup();

        Completions {
            items: all_candidates,
            selected: 0,
        }
    }
}

/// Wrapper for Rc<RefCell<BasicCompletionProvider>> that implements CompletionProvider
pub struct SharedCompletionProvider {
    inner: Rc<RefCell<BasicCompletionProvider>>,
}

impl SharedCompletionProvider {
    pub fn new(provider: Rc<RefCell<BasicCompletionProvider>>) -> Self {
        Self { inner: provider }
    }
}

impl CompletionProvider for SharedCompletionProvider {
    fn generate_completions(&self, input: &str) -> Completions {
        self.inner.borrow().generate_completions(input)
    }
}
