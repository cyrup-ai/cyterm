use portable_pty::CommandBuilder;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

/// Serializable configuration for a terminal session
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionConfig {
    /// Session name/identifier
    pub name: String,

    /// Working directory for the session
    pub cwd: Option<PathBuf>,

    /// Environment variables to set (overrides inherited env)
    pub env_vars: HashMap<String, String>,

    /// Environment variables to remove from inherited env
    pub env_remove: Vec<String>,

    /// Whether to clear all inherited environment variables
    pub env_clear: bool,

    /// Unix umask for file creation (Unix only)
    #[cfg(unix)]
    pub umask: Option<u16>,

    /// Whether PTY should be the controlling terminal
    pub controlling_tty: bool,

    /// Terminal size (cols, rows)
    pub terminal_size: (u16, u16),
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            cwd: std::env::current_dir().ok(),
            env_vars: HashMap::new(),
            env_remove: Vec::new(),
            env_clear: false,
            #[cfg(unix)]
            umask: None,
            controlling_tty: true,
            terminal_size: (80, 24),
        }
    }
}

impl SessionConfig {
    /// Convert SessionConfig to CommandBuilder
    pub fn to_command_builder(&self) -> CommandBuilder {
        let mut cmd = CommandBuilder::new_default_prog();

        // Set working directory
        if let Some(cwd) = &self.cwd {
            cmd.cwd(cwd);
        }

        // Clear environment if requested
        if self.env_clear {
            cmd.env_clear();
        }

        // Remove specific env vars
        for key in &self.env_remove {
            cmd.env_remove(key);
        }

        // Set environment variables
        for (key, value) in &self.env_vars {
            cmd.env(key, value);
        }

        // Set umask (Unix only)
        #[cfg(unix)]
        if let Some(mask) = self.umask {
            cmd.umask(Some(mask));
        }

        // Set controlling TTY behavior
        cmd.set_controlling_tty(self.controlling_tty);

        cmd
    }
}

/// Minimal session configuration for persistence (excludes env vars)
///
/// This struct contains only the fields that should be persisted across sessions.
/// Environment variables are intentionally excluded for security/privacy.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionConfigPersisted {
    /// Session name/identifier
    pub name: String,
    /// Working directory for the session
    pub cwd: Option<PathBuf>,
    /// Whether PTY should be the controlling terminal
    pub controlling_tty: bool,
    /// Terminal size (cols, rows)
    pub terminal_size: (u16, u16),
}

impl From<&SessionConfig> for SessionConfigPersisted {
    fn from(config: &SessionConfig) -> Self {
        Self {
            name: config.name.clone(),
            cwd: config.cwd.clone(),
            controlling_tty: config.controlling_tty,
            terminal_size: config.terminal_size,
        }
    }
}

impl From<SessionConfigPersisted> for SessionConfig {
    fn from(persisted: SessionConfigPersisted) -> Self {
        Self {
            name: persisted.name,
            cwd: persisted.cwd,
            env_vars: HashMap::new(),
            env_remove: Vec::new(),
            env_clear: false,
            #[cfg(unix)]
            umask: None,
            controlling_tty: persisted.controlling_tty,
            terminal_size: persisted.terminal_size,
        }
    }
}

/// Atomic file write using temp file + fsync + rename pattern
///
/// Prevents corruption from crashes during write by:
/// 1. Writing to temp file ({path}.tmp.{pid})
/// 2. Fsyncing temp file to disk
/// 3. Fsyncing parent directory
/// 4. Atomically renaming temp to target
///
/// If crash occurs before rename, old file remains intact.
pub fn atomic_write(path: impl AsRef<std::path::Path>, contents: &[u8]) -> color_eyre::Result<()> {
    use std::fs::File;

    let path = path.as_ref();
    let pid = std::process::id();

    // Create temp file path with PID to avoid conflicts
    // Appends .tmp.{pid} to full path (not replacing extension)
    let temp_path = PathBuf::from(format!("{}.tmp.{}", path.display(), pid));

    // Ensure parent directory exists
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Write to temp file
    std::fs::write(&temp_path, contents)?;

    // Fsync the temp file to ensure data is on disk
    let file = File::open(&temp_path)?;
    file.sync_all()?;
    drop(file);

    // Fsync parent directory to ensure directory entry is persisted
    if let Some(parent) = path.parent() {
        let parent_file = File::open(parent)?;
        parent_file.sync_all()?;
    }

    // Atomic rename - if this succeeds, data is safely persisted
    std::fs::rename(&temp_path, path)?;

    Ok(())
}

/// Complete session state including config and history
///
/// Used for persisting and restoring sessions across app restarts.
/// Stores the minimal session configuration (cwd, terminal size) and
/// command history. Environment variables are NOT persisted.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionState {
    /// Minimal session configuration (cwd, terminal size - NO env vars)
    pub config: SessionConfigPersisted,
    /// Command history with outputs
    pub history: Vec<crate::types::HistoryEntry>,
    /// Unique session identifier
    pub session_id: String,
    /// Last time this state was saved
    pub last_updated: SystemTime,
}

impl SessionState {
    /// Save session state to file using atomic write
    pub fn save_to_file(&self, path: impl AsRef<std::path::Path>) -> color_eyre::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        atomic_write(path, json.as_bytes())?;
        Ok(())
    }

    /// Load session state from file
    ///
    /// Returns None if file doesn't exist or can't be deserialized,
    /// ensuring app always starts even if session file is corrupted.
    pub fn load_from_file(path: impl AsRef<std::path::Path>) -> color_eyre::Result<Option<Self>> {
        let path = path.as_ref();
        if !path.exists() {
            return Ok(None);
        }

        match std::fs::read_to_string(path) {
            Ok(json) => match serde_json::from_str(&json) {
                Ok(state) => Ok(Some(state)),
                Err(e) => {
                    tracing::warn!("Failed to deserialize session state: {}", e);
                    Ok(None)
                }
            },
            Err(e) => {
                tracing::warn!("Failed to read session state file: {}", e);
                Ok(None)
            }
        }
    }
}
