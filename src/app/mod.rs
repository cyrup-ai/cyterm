use crate::action::Action;
use crate::components::completion_manager::CompletionManager;
use crate::components::Component;
use crate::config::{get_config_dir, Config};
use crate::executor::SessionConfig;
use std::{
    cell::RefCell, collections::HashMap, fs, io::Read, path::PathBuf, rc::Rc, time::Instant,
};

pub mod commands;
pub mod completion;
pub mod cursor;

use crate::types::{CommandHistory, Completions, HistoryEntry, JobInfo, Mode};
use commands::{process_slash_command, CommandResult};

// Import completion provider types
use completion::{
    BasicCompletionProvider, CompletionProvider, CompositeCompletionProvider,
    FileSystemCompletionProvider, SharedCompletionProvider,
};

/// Main application state
pub struct App {
    // TUI configuration
    pub tick_rate: f64,
    pub frame_rate: f64,
    pub should_quit: bool,
    pub should_suspend: bool,
    pub initial_command: Option<String>,

    // Component system
    components: HashMap<String, Box<dyn Component>>,

    // JobRunner and session (moved from main.rs)
    job_runner: Option<crate::executor::JobRunner>,
    job_rx: Option<tokio::sync::mpsc::UnboundedReceiver<crate::message::CommandOutput>>,
    session_id: Option<String>,
    session_config: Option<SessionConfig>,

    // Completion system
    completion_provider: Box<dyn CompletionProvider>,
    current_completions: Completions,

    /// Direct access to command provider for runtime modifications
    command_provider: Rc<RefCell<BasicCompletionProvider>>,

    // App-level state (not UI state)
    pub command_history: CommandHistory,
    pub show_unified_view: bool,
    pub last_frame_time: Instant,
    pub config: Config,
    pub mode: Mode,
    pub interactive_mode: bool,
}

impl App {
    // Define a constant for the maximum command history size
    const MAX_COMMAND_HISTORY: usize = 1000;

    pub fn new(config: Config) -> Self {
        use crate::components::*;

        let (action_tx, _action_rx) = tokio::sync::mpsc::unbounded_channel();

        let mut components: HashMap<String, Box<dyn Component>> = HashMap::new();

        // Initialize components
        components.insert("job_view".to_string(), Box::new(job_view::JobView::new()));
        components.insert(
            "unified_view".to_string(),
            Box::new(unified_view::UnifiedView::new()),
        );
        components.insert(
            "command_prompt".to_string(),
            Box::new(command_prompt::CommandPrompt::new()),
        );
        components.insert(
            "status_bar".to_string(),
            Box::new(status_bar::StatusBar::new()),
        );
        components.insert(
            "help_view".to_string(),
            Box::new(help_view::HelpView::new()),
        );
        components.insert("fps".to_string(), Box::new(fps::FpsCounter::new()));

        // Register action handlers and config for all components
        for component in components.values_mut() {
            let _ = component.register_action_handler(action_tx.clone());
            let _ = component.register_config_handler(config.clone());
        }

        // Setup composite completion provider
        let mut composite_provider = CompositeCompletionProvider::new();

        // Create command provider
        let mut command_provider = if config.completion.profile == "custom"
            && !config.completion.custom_commands.is_empty()
        {
            BasicCompletionProvider::new(config.completion.custom_commands.clone())
        } else {
            BasicCompletionProvider::from_profile(&config.completion.profile)
        };

        // Add configured commands/keywords
        for cmd in &config.completion.additional_commands {
            command_provider.add_command(cmd.clone());
        }
        for kw in &config.completion.additional_keywords {
            command_provider.add_keyword(kw.clone());
        }

        // Wrap in Rc<RefCell> for shared mutable access
        let command_provider_shared = Rc::new(RefCell::new(command_provider));

        // Initialize CompletionManager with mutable provider access
        components.insert(
            "completion_manager".to_string(),
            Box::new(CompletionManager::new(
                command_provider_shared.clone(),
                config.completion.additional_commands.clone(),
                config.completion.additional_keywords.clone(),
            )),
        );

        // Add to composite via wrapper
        let wrapper = SharedCompletionProvider::new(command_provider_shared.clone());
        composite_provider.add_provider(Box::new(wrapper));

        // Add file system provider
        let file_provider = if let Some(base_path) = &config.completion.filesystem_base_path {
            FileSystemCompletionProvider::new(std::path::PathBuf::from(base_path))
        } else {
            FileSystemCompletionProvider::default()
        };
        composite_provider.add_provider(Box::new(file_provider));

        let mut app = Self {
            tick_rate: 4.0,
            frame_rate: 60.0,
            should_quit: false,
            should_suspend: false,
            initial_command: None,
            components,
            job_runner: None,
            job_rx: None,
            session_id: None,
            session_config: None,
            completion_provider: Box::new(composite_provider),
            current_completions: Completions::default(),
            command_provider: command_provider_shared,
            command_history: CommandHistory::new(Self::MAX_COMMAND_HISTORY),
            show_unified_view: true,
            last_frame_time: Instant::now(),
            config,
            mode: Mode::Command,
            interactive_mode: false,
        };

        // Try to load command history from file
        if let Err(e) = app.load_history() {
            // Just ignore errors during load - might be first run
            tracing::info!("Could not load command history: {}", e);
        }

        app
    }

    /// Get the history file path
    fn history_file_path() -> color_eyre::Result<PathBuf> {
        let mut path = dirs_next::home_dir()
            .ok_or_else(|| color_eyre::eyre::eyre!("Could not locate home directory"))?;
        path.push(".cyrun_history");
        Ok(path)
    }

    /// Get the session state file path
    fn session_state_path() -> color_eyre::Result<PathBuf> {
        let config_dir = get_config_dir();
        Ok(config_dir.join("session.json"))
    }

    /// Load command history from file
    pub fn load_history(&mut self) -> color_eyre::Result<()> {
        let path = Self::history_file_path()?;

        // If the file doesn't exist, that's ok
        if !path.exists() {
            return Ok(());
        }

        let mut file = fs::File::open(path)?;
        let mut contents = String::new();
        file.read_to_string(&mut contents)?;

        // Parse the file - each line is a command
        self.command_history.items = contents
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.to_string())
            .take(self.command_history.max_size)
            .collect();

        Ok(())
    }

    /// Create app with custom tick/frame rates and initial command
    pub fn new_with_rates(
        tick_rate: f64,
        frame_rate: f64,
        initial_command: Option<String>,
        config: Config,
    ) -> color_eyre::Result<Self> {
        let mut app = Self::new(config);
        app.tick_rate = tick_rate;
        app.frame_rate = frame_rate;
        app.initial_command = initial_command;
        Ok(app)
    }

    /// Get the current mode for keybinding lookup
    pub fn current_mode(&self) -> Mode {
        self.mode
    }

    /// Convenience accessor for command input
    pub fn command_input(&self) -> &str {
        use crate::components::command_prompt::CommandPrompt;
        if let Some(prompt) = self.get_component::<CommandPrompt>("command_prompt") {
            prompt.get_input()
        } else {
            ""
        }
    }

    /// Save command history to file
    pub fn save_history(&self) -> color_eyre::Result<()> {
        use crate::executor::session_config::atomic_write;

        let path = Self::history_file_path()?;

        // Join commands with newlines and write atomically
        let history_str = self.command_history.items.join("\n");
        atomic_write(path, history_str.as_bytes())?;

        Ok(())
    }

    /// Save current session state (config + history) to disk
    pub fn save_session_state(&self) -> color_eyre::Result<()> {
        use crate::components::unified_view::UnifiedView;
        use crate::executor::session_config::{SessionConfigPersisted, SessionState};

        // Clone history once, conditionally based on size
        let history = if let Some(unified) = self.get_component::<UnifiedView>("unified_view") {
            if unified.entries.len() > 1000 {
                // Only keep last 1000 entries to prevent unbounded growth
                unified.entries[unified.entries.len() - 1000..].to_vec()
            } else {
                unified.entries.clone()
            }
        } else {
            Vec::new()
        };

        // Use actual session config if available, otherwise create minimal default
        let config = self
            .session_config
            .as_ref()
            .map(SessionConfigPersisted::from)
            .unwrap_or_else(|| SessionConfigPersisted {
                name: "default".to_string(),
                cwd: std::env::current_dir().ok(),
                controlling_tty: true,
                terminal_size: (80, 24),
            });

        let session_id = self
            .session_id
            .clone()
            .unwrap_or_else(|| "default".to_string());

        let state = SessionState {
            config,
            history,
            session_id,
            last_updated: std::time::SystemTime::now(),
        };

        let path = Self::session_state_path()?;
        state.save_to_file(path)?;
        Ok(())
    }

    pub fn submit_command(&mut self) -> Option<String> {
        use crate::components::command_prompt::CommandPrompt;
        use crate::components::unified_view::UnifiedView;

        let prompt = self.get_component_mut::<CommandPrompt>("command_prompt")?;
        let input = prompt.get_input().trim();

        if input.is_empty() {
            return None;
        }

        let command = input.to_string();

        // Handle slash commands and colon shortcuts
        if command.starts_with('/') || command.starts_with(':') {
            let result = process_slash_command(&command, self);

            match result {
                CommandResult::CommandHandled { message, status } => {
                    // Handle /clear specially
                    if command.starts_with("/clear") || command.starts_with(":c") {
                        self.command_history.items.clear();
                        if let Some(unified) = self.get_component_mut::<UnifiedView>("unified_view")
                        {
                            unified.entries.clear();
                        }
                    }

                    // Add entry if message exists
                    if let Some(msg) = message {
                        if let Some(unified) = self.get_component_mut::<UnifiedView>("unified_view")
                        {
                            unified.entries.push(HistoryEntry {
                                command: command.clone(),
                                output: msg,
                                status: status.as_str().to_string(),
                                highlighted_output: None,
                                screen: None,
                            });
                        }
                    }

                    // Clear prompt
                    if let Some(prompt) = self.get_component_mut::<CommandPrompt>("command_prompt")
                    {
                        prompt.clear();
                    }
                    return None;
                }
                CommandResult::SwitchView { unified } => {
                    self.show_unified_view = unified;
                    if let Some(prompt) = self.get_component_mut::<CommandPrompt>("command_prompt")
                    {
                        prompt.clear();
                    }
                    return None;
                }
                CommandResult::Quit => {
                    if let Err(e) = self.save_history() {
                        tracing::warn!("Failed to save command history: {}", e);
                    }
                    std::process::exit(0);
                }
                CommandResult::NotHandled => {
                    // Continue with normal command processing
                }
            }
        }

        // Add command to history if it's valid
        self.command_history.add(command.clone());

        // Clear input
        if let Some(prompt) = self.get_component_mut::<CommandPrompt>("command_prompt") {
            prompt.clear();
        }

        Some(command)
    }

    pub fn handle_job_started(&mut self, job_info: JobInfo) {
        use crate::components::*;

        if let Some(job_view) = self.get_component_mut::<job_view::JobView>("job_view") {
            job_view.add_job(job_info.clone());
        }

        if !job_info.command.starts_with("help") {
            if let Some(unified) =
                self.get_component_mut::<unified_view::UnifiedView>("unified_view")
            {
                unified.add_entry(HistoryEntry {
                    command: job_info.command,
                    output: String::new(),
                    status: "Running".to_string(),
                    highlighted_output: None,
                    screen: None,
                });
            }
        }
    }

    pub fn handle_job_output(&mut self, id: &str, screen: Option<vt100::Screen>) {
        use crate::components::*;

        if let Some(job_view) = self.get_component_mut::<job_view::JobView>("job_view") {
            if let Some(job) = job_view.jobs.get_mut(id) {
                job.current_screen = screen.clone();
            }
        }

        if let Some(unified) = self.get_component_mut::<unified_view::UnifiedView>("unified_view") {
            if let Some(entry) = unified.entries.last_mut() {
                entry.screen = screen.clone();
                if let Some(s) = &screen {
                    entry.output = s.contents();
                }
            }
        }
    }

    pub fn handle_job_completed(&mut self, id: &str, success: bool) {
        use crate::components::*;

        if let Some(job_view) = self.get_component_mut::<job_view::JobView>("job_view") {
            if let Some(job) = job_view.jobs.get_mut(id) {
                job.complete(success);
            }
        }

        if let Some(unified) = self.get_component_mut::<unified_view::UnifiedView>("unified_view") {
            if let Some(entry) = unified.entries.last_mut() {
                entry.status = if success {
                    "Completed".to_string()
                } else {
                    "Failed".to_string()
                };
            }
        }

        // Save session state after job completion
        if let Err(e) = self.save_session_state() {
            tracing::warn!("Failed to save session state: {}", e);
        }
    }

    pub fn handle_job_cancelled(&mut self, id: &str) {
        use crate::components::*;

        if let Some(job_view) = self.get_component_mut::<job_view::JobView>("job_view") {
            if let Some(job) = job_view.jobs.get_mut(id) {
                job.cancel();
            }
        }

        if let Some(unified) = self.get_component_mut::<unified_view::UnifiedView>("unified_view") {
            if let Some(entry) = unified.entries.last_mut() {
                entry.status = "Cancelled".to_string();
            }
        }
    }

    /// Reset completions when input changes
    pub fn reset_completions(&mut self) {
        self.current_completions = Completions::default();
    }

    pub fn handle_action(&mut self, action: Action) -> color_eyre::Result<()> {
        use crate::components::command_prompt::CommandPrompt;

        // Handle app-level actions that need direct access to state
        let new_input = match &action {
            Action::HistoryPrev => {
                if let Some(prompt) = self.get_component::<CommandPrompt>("command_prompt") {
                    let mut input = prompt.get_input().to_string();
                    self.command_history.previous(&mut input);
                    Some(input)
                } else {
                    None
                }
            }
            Action::HistoryNext => {
                if let Some(prompt) = self.get_component::<CommandPrompt>("command_prompt") {
                    let mut input = prompt.get_input().to_string();
                    self.command_history.next(&mut input);
                    Some(input)
                } else {
                    None
                }
            }
            Action::CommandComplete => {
                if let Some(prompt) = self.get_component::<CommandPrompt>("command_prompt") {
                    let input = prompt.get_input();

                    // Generate completions if we don't have any yet, or if input changed
                    if self.current_completions.is_empty() {
                        self.current_completions =
                            self.completion_provider.generate_completions(input);
                    }

                    // If still empty, nothing to complete
                    if self.current_completions.is_empty() {
                        None
                    } else {
                        // Get current completion and apply it
                        if let Some(completion) = self.current_completions.current() {
                            let new_input = completion.clone();
                            // Move to next for next Tab press (cycling)
                            self.current_completions.next();
                            Some(new_input)
                        } else {
                            None
                        }
                    }
                } else {
                    None
                }
            }
            Action::CommandCompleteReverse => {
                if let Some(prompt) = self.get_component::<CommandPrompt>("command_prompt") {
                    let input = prompt.get_input();

                    // Generate completions if we don't have any yet
                    if self.current_completions.is_empty() {
                        self.current_completions =
                            self.completion_provider.generate_completions(input);
                    }

                    // If still empty, nothing to complete
                    if self.current_completions.is_empty() {
                        None
                    } else {
                        // Get current completion and apply it
                        if let Some(completion) = self.current_completions.current() {
                            let new_input = completion.clone();
                            // Move to PREVIOUS for next Shift+Tab press (backward cycling)
                            self.current_completions.prev();
                            Some(new_input)
                        } else {
                            None
                        }
                    }
                } else {
                    None
                }
            }
            Action::ToggleView => {
                self.show_unified_view = !self.show_unified_view;
                None
            }
            _ => None,
        };

        // Handle interactive mode toggle
        if matches!(&action, Action::ToggleInteractiveMode) {
            self.interactive_mode = !self.interactive_mode;
            let mode_text = if self.interactive_mode {
                "INTERACTIVE"
            } else {
                "COMMAND"
            };
            tracing::info!("Switched to {} mode", mode_text);
        }

        // Handle job cancellation actions
        let needs_cancellation =
            matches!(&action, Action::CancelSelectedJob | Action::CancelAllJobs);

        if needs_cancellation {
            match &action {
                Action::CancelSelectedJob => {
                    // Get selected job ID from JobView
                    if let Some(job_view) =
                        self.get_component::<crate::components::job_view::JobView>("job_view")
                    {
                        if let Some(selected_idx) = job_view.selected_job_index {
                            if let Some(job_id) = job_view.job_order.get(selected_idx) {
                                let job_id = job_id.clone();

                                // Only cancel if job_runner exists
                                if let Some(job_runner) = &self.job_runner {
                                    let job_runner = job_runner.clone();

                                    tokio::spawn(async move {
                                        if job_runner.cancel_job(&job_id).await {
                                            tracing::info!("Cancelled job: {}", job_id);
                                        } else {
                                            tracing::warn!(
                                                "Job {} not found or already finished",
                                                job_id
                                            );
                                        }
                                    });
                                }
                            }
                        }
                    }
                }
                Action::CancelAllJobs => {
                    if let Some(job_runner) = &self.job_runner {
                        let job_runner = job_runner.clone();

                        tokio::spawn(async move {
                            let count = job_runner.cancel_all_jobs().await;
                            tracing::info!("Cancelled {} running jobs", count);
                        });
                    }
                }
                _ => {}
            }
        }

        // Apply new input if needed
        if let Some(input) = new_input {
            if let Some(prompt) = self.get_component_mut::<CommandPrompt>("command_prompt") {
                prompt.clear();
                for c in input.chars() {
                    let _ = prompt.update(Action::InsertChar(c));
                }
            }
        }

        // Broadcast to all components - they handle what's relevant
        for component in self.components.values_mut() {
            let _ = component.update(action.clone());
        }

        // Reset completions when input changes
        match action {
            Action::InsertChar(_) | Action::Backspace | Action::Delete => {
                self.reset_completions();
            }
            _ => {}
        }

        Ok(())
    }

    /// Get a component by name with type casting
    pub fn get_component<T: Component + 'static>(&self, name: &str) -> Option<&T> {
        self.components
            .get(name)
            .and_then(|c| c.as_any().downcast_ref::<T>())
    }

    /// Get a mutable component by name with type casting
    pub fn get_component_mut<T: Component + 'static>(&mut self, name: &str) -> Option<&mut T> {
        self.components
            .get_mut(name)
            .and_then(|c| c.as_any_mut().downcast_mut::<T>())
    }

    /// Render using component system
    pub fn draw(&mut self, frame: &mut ratatui::Frame) -> color_eyre::Result<()> {
        use crate::components::*;
        use ratatui::layout::{Constraint, Direction, Layout};

        let area = frame.area();

        // Check if completion manager is visible - it takes over full screen
        if let Some(manager) =
            self.get_component_mut::<completion_manager::CompletionManager>("completion_manager")
        {
            if manager.is_visible() {
                manager.draw(frame, area)?;
                return Ok(()); // Early return - manager has full control
            }
        }

        // Normal UI rendering continues here...
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(5),    // Main view area
                Constraint::Length(4), // Command prompt
                Constraint::Length(1), // Status bar
            ])
            .split(area);

        // Components own their state - just draw them!
        if self.show_unified_view {
            if let Some(unified) =
                self.get_component_mut::<unified_view::UnifiedView>("unified_view")
            {
                unified.draw(frame, layout[0])?;
            }
        } else {
            if let Some(job_view) = self.get_component_mut::<job_view::JobView>("job_view") {
                job_view.draw(frame, layout[0])?;
            }
        }

        if let Some(prompt) =
            self.get_component_mut::<command_prompt::CommandPrompt>("command_prompt")
        {
            prompt.draw(frame, layout[1])?;
        }

        if let Some(status) = self.get_component_mut::<status_bar::StatusBar>("status_bar") {
            status.draw(frame, layout[2])?;
        }

        Ok(())
    }

    /// Main application event loop
    ///
    /// This replaces the run_app function from main.rs with a clean,
    /// channel-based architecture.
    pub async fn run(&mut self) -> color_eyre::Result<()> {
        use crate::executor::JobRunner;
        use crate::tui::Tui;

        // Create TUI with configured rates
        let mut tui = Tui::new()?
            .tick_rate(self.tick_rate)
            .frame_rate(self.frame_rate)
            .mouse(true)
            .paste(true);

        // Enter alternate screen and start event loop
        tui.enter()?;

        // Create JobRunner (moved from main.rs)
        let (job_runner, job_rx) = JobRunner::new();

        // Try to load previous session state
        let session_state = {
            use crate::executor::session_config::SessionState;
            let path = Self::session_state_path()?;
            SessionState::load_from_file(path)?
        };

        let session_config = session_state
            .as_ref()
            .map(|s| SessionConfig::from(s.config.clone()))
            .unwrap_or_else(SessionConfig::default);

        let session_id = job_runner.create_session(session_config.clone()).await?;

        self.job_runner = Some(job_runner.clone());
        self.job_rx = Some(job_rx);
        self.session_id = Some(session_id.clone());
        self.session_config = Some(session_config);

        // Restore history if session state was loaded
        if let Some(state) = session_state {
            use crate::components::unified_view;
            if let Some(unified) =
                self.get_component_mut::<unified_view::UnifiedView>("unified_view")
            {
                unified.entries = state.history;
            }
        }

        // Run initial command if provided
        if let Some(cmd) = self.initial_command.take() {
            job_runner.send_to_session(&session_id, cmd).await.ok();
        }

        // Main event loop
        loop {
            // 1. Handle TUI events (Tick, Render, Key, Resize, etc.)
            if let Some(event) = tui.next_event() {
                self.handle_tui_event(&mut tui, event)?;
            }

            // 2. Handle job updates (non-blocking)
            if let Some(job_rx) = &mut self.job_rx {
                if let Ok(job_event) = job_rx.try_recv() {
                    self.handle_job_event(job_event)?;
                }
            }

            // 3. Check exit conditions
            if self.should_quit {
                // Save session state before exiting
                if let Err(e) = self.save_session_state() {
                    tracing::warn!("Failed to save session state on shutdown: {}", e);
                }
                self.save_history()?;
                break;
            }

            if self.should_suspend {
                tui.suspend()?;
                self.should_suspend = false;
                tui.enter()?;
            }

            // Small yield to prevent CPU spinning
            tokio::time::sleep(tokio::time::Duration::from_micros(100)).await;
        }

        // Cleanup
        tui.exit()?;
        Ok(())
    }

    /// Handle TUI events from the Tui event loop
    fn handle_tui_event(
        &mut self,
        tui: &mut crate::tui::Tui,
        event: crate::tui::Event,
    ) -> color_eyre::Result<()> {
        match event {
            crate::tui::Event::Init => {
                // Initial setup if needed
            }
            crate::tui::Event::Quit => {
                self.should_quit = true;
            }
            crate::tui::Event::Tick => {
                // Logic updates at tick_rate (default 4Hz)
                self.last_frame_time = Instant::now();
            }
            crate::tui::Event::Render => {
                // Render at frame_rate (default 60Hz)
                tui.draw(|f| {
                    if let Err(e) = self.draw(f) {
                        tracing::error!("UI render error: {}", e);
                    }
                })?;
            }
            crate::tui::Event::Key(key) => {
                // Handle keyboard input
                self.handle_key_event(key)?;
            }
            crate::tui::Event::Resize(w, h) => {
                // Resize the active terminal session when window is resized
                // Note: Event provides (cols, rows) but resize_session expects (rows, cols)
                if let (Some(job_runner), Some(session_id)) = (&self.job_runner, &self.session_id) {
                    let job_runner = job_runner.clone();
                    let session_id = session_id.clone();
                    tokio::spawn(async move {
                        if let Err(e) = job_runner.resize_session(&session_id, h, w).await {
                            tracing::warn!("Failed to resize terminal session: {}", e);
                        }
                    });
                }
            }
            crate::tui::Event::FocusGained | crate::tui::Event::FocusLost => {
                // Could be used for UI feedback
            }
            crate::tui::Event::Paste(s) => {
                // Handle bracketed paste (if enabled)
                for c in s.chars() {
                    self.handle_action(Action::InsertChar(c))?;
                }
            }
            crate::tui::Event::Mouse(mouse) => {
                use crossterm::event::MouseEventKind;

                match mouse.kind {
                    MouseEventKind::ScrollUp => {
                        self.handle_action(Action::ScrollUp)?;
                    }
                    MouseEventKind::ScrollDown => {
                        self.handle_action(Action::ScrollDown)?;
                    }
                    _ => {
                        // Ignore other mouse events for now
                        // Future: MouseEventKind::Down(MouseButton::Left) for click-to-select
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Handle keyboard events and convert to actions
    fn handle_key_event(&mut self, key: crossterm::event::KeyEvent) -> color_eyre::Result<()> {
        use crossterm::event::{KeyCode, KeyModifiers};

        // ═══════════════════════════════════════════════════════════════
        // KEYBOARD EVENT ROUTING (SINGLE ENTRY POINT)
        // ═══════════════════════════════════════════════════════════════

        // Check for Ctrl+I (mode toggle) FIRST - works in BOTH modes
        if matches!(key.code, KeyCode::Char('i')) && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.handle_action(Action::ToggleInteractiveMode)?;
            return Ok(());
        }

        // INTERACTIVE MODE: Forward ALL keys directly to PTY
        if self.interactive_mode {
            if let (Some(job_runner), Some(session_id)) = (&self.job_runner, &self.session_id) {
                let session_id = session_id.clone();
                let job_runner = job_runner.clone();
                let key_clone = key;

                tokio::spawn(async move {
                    if let Some(terminal) = job_runner.get_terminal(&session_id).await {
                        // Use Terminal's keyboard forwarding method!
                        if let Err(e) = terminal.process_keyboard_event(&key_clone).await {
                            tracing::error!("Failed to forward keyboard event to PTY: {}", e);
                        }
                    } else {
                        tracing::warn!("Terminal not found for session: {}", session_id);
                    }
                });
            }
            return Ok(());
        }

        // COMMAND MODE: Normal keybinding + command prompt handling
        // First, try to look up action from config-driven keybindings
        let current_mode = self.current_mode();
        let config_action = self
            .config
            .keybindings
            .get(&current_mode)
            .and_then(|mode_bindings| mode_bindings.get(&vec![key]))
            .cloned();

        let action = if let Some(action) = config_action {
            // Config-driven keybinding found
            Some(action)
        } else {
            // Fallback to hardcoded keybindings for backward compatibility
            match key.code {
                // Quit actions
                KeyCode::Char('q') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    Some(Action::Quit)
                }
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    Some(Action::Quit)
                }

                // Ctrl+M - Toggle Completion Manager
                KeyCode::Char('m') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    Some(Action::ToggleCompletionManager)
                }

                // Text input
                KeyCode::Char('\n') => Some(Action::InsertNewline),
                KeyCode::Char(c) => Some(Action::InsertChar(c)),

                // Editing
                KeyCode::Backspace => Some(Action::Backspace),
                KeyCode::Delete => Some(Action::Delete),

                // Cursor movement
                KeyCode::Left => Some(Action::CursorLeft),
                KeyCode::Right => Some(Action::CursorRight),
                KeyCode::Up => {
                    if key.modifiers.contains(KeyModifiers::CONTROL) {
                        Some(Action::ScrollUp)
                    } else {
                        Some(Action::HistoryPrev)
                    }
                }
                KeyCode::Down => {
                    if key.modifiers.contains(KeyModifiers::CONTROL) {
                        Some(Action::ScrollDown)
                    } else {
                        Some(Action::HistoryNext)
                    }
                }

                // Scrolling
                KeyCode::PageUp => Some(Action::PageUp),
                KeyCode::PageDown => Some(Action::PageDown),

                // Tab handling
                KeyCode::Tab => {
                    let is_completing = self.command_input().starts_with('/')
                        || self.command_input().starts_with(':');

                    if is_completing && key.modifiers.contains(KeyModifiers::SHIFT) {
                        Some(Action::CommandCompleteReverse) // Shift+Tab cycles backward
                    } else if is_completing {
                        Some(Action::CommandComplete) // Tab cycles forward
                    } else {
                        Some(Action::ToggleTab) // Not in completion mode
                    }
                }

                // Enter/Return
                KeyCode::Enter => {
                    if key.modifiers.contains(KeyModifiers::SHIFT) {
                        Some(Action::InsertNewline)
                    } else {
                        Some(Action::ExecuteCommand)
                    }
                }

                _ => None,
            }
        };

        if let Some(action) = action {
            match action {
                Action::Quit => {
                    self.should_quit = true;
                }
                Action::ExecuteCommand => {
                    self.handle_execute_command()?;
                }
                _ => {
                    self.handle_action(action)?;
                }
            }
        }

        Ok(())
    }

    /// Handle command execution (needs JobRunner)
    fn handle_execute_command(&mut self) -> color_eyre::Result<()> {
        if let Some(cmd) = self.submit_command() {
            if let (Some(job_runner), Some(session_id)) = (&self.job_runner, &self.session_id) {
                let job_runner = job_runner.clone();
                let session_id = session_id.clone();

                tokio::spawn(async move {
                    if let Err(e) = job_runner.send_to_session(&session_id, cmd).await {
                        tracing::error!("Failed to send command to session: {}", e);
                    }
                });
            }
        }
        Ok(())
    }

    /// Handle job events from JobRunner
    fn handle_job_event(&mut self, event: crate::message::CommandOutput) -> color_eyre::Result<()> {
        match event {
            crate::message::CommandOutput::Started(job_info) => {
                self.handle_job_started(job_info);
            }
            crate::message::CommandOutput::Output { id, screen } => {
                self.handle_job_output(&id, screen);
            }
            crate::message::CommandOutput::Completed { id, success } => {
                self.handle_job_completed(&id, success);
            }
            crate::message::CommandOutput::Cancelled(id) => {
                self.handle_job_cancelled(&id);
            }
        }
        Ok(())
    }

    /// Add a command to completion at runtime
    pub fn add_completion_command(&self, command: String) {
        self.command_provider.borrow_mut().add_command(command);
    }

    /// Add a keyword to completion at runtime
    pub fn add_completion_keyword(&self, keyword: String) {
        self.command_provider.borrow_mut().add_keyword(keyword);
    }

    /// Remove a command from completion at runtime
    pub fn remove_completion_command(&self, command: String) -> bool {
        self.command_provider.borrow_mut().remove_command(&command)
    }

    /// Remove a keyword from completion at runtime
    pub fn remove_completion_keyword(&self, keyword: String) -> bool {
        self.command_provider.borrow_mut().remove_keyword(&keyword)
    }

    /// Get list of all active commands
    pub fn list_completion_commands(&self) -> Vec<String> {
        self.command_provider.borrow().list_commands()
    }

    /// Get list of all active keywords
    pub fn list_completion_keywords(&self) -> Vec<String> {
        self.command_provider.borrow().list_keywords()
    }
}
