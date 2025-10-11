use crate::action::Action;
use crate::components::Component;
use crate::config::Config;
use std::{collections::HashMap, time::Instant};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

pub mod commands;
pub mod completion;
pub mod cursor;
pub mod history;
pub mod types;

use commands::{process_slash_command, CommandResult};
use history::CommandHistory;
use types::{HistoryEntry, JobInfo};

/// Main application state
pub struct App {
    // Component system
    components: HashMap<String, Box<dyn Component>>,
    action_tx: Option<UnboundedSender<Action>>,
    action_rx: Option<UnboundedReceiver<Action>>,

    // App-level state (not UI state)
    pub command_history: CommandHistory,
    pub show_unified_view: bool,
    pub last_frame_time: Instant,
    pub config: Config,
}

impl App {
    // Define a constant for the maximum command history size
    const MAX_COMMAND_HISTORY: usize = 1000;

    pub fn new(config: Config) -> Self {
        use crate::components::*;

        let (action_tx, action_rx) = tokio::sync::mpsc::unbounded_channel();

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

        let mut app = Self {
            components,
            action_tx: Some(action_tx),
            action_rx: Some(action_rx),
            command_history: CommandHistory::new(Self::MAX_COMMAND_HISTORY),
            show_unified_view: true,
            last_frame_time: Instant::now(),
            config,
        };

        // Try to load command history from file
        if let Err(e) = app.command_history.load() {
            // Just ignore errors during load - might be first run
            eprintln!("Note: Could not load command history: {}", e);
        }

        app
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

    /// Convenience accessor for cursor position
    pub fn cursor_position(&self) -> usize {
        use crate::components::command_prompt::CommandPrompt;
        if let Some(prompt) = self.get_component::<CommandPrompt>("command_prompt") {
            prompt.get_cursor_editor().position
        } else {
            0
        }
    }

    /// Load command history from file
    pub fn load_history(&mut self) -> color_eyre::Result<()> {
        self.command_history.load()
    }

    /// Save command history to file
    pub fn save_history(&self) -> color_eyre::Result<()> {
        self.command_history.save()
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
            // Get mutable access to unified view entries for slash command processing
            let mut entries_temp =
                if let Some(unified) = self.get_component_mut::<UnifiedView>("unified_view") {
                    std::mem::take(&mut unified.entries)
                } else {
                    Vec::new()
                };

            let result =
                process_slash_command(&command, &mut entries_temp, &mut self.command_history.items);

            // Put entries back
            if let Some(unified) = self.get_component_mut::<UnifiedView>("unified_view") {
                unified.entries = entries_temp;
            }

            match result {
                CommandResult::CommandHandled => {
                    if let Some(prompt) = self.get_component_mut::<CommandPrompt>("command_prompt")
                    {
                        prompt.clear();
                    }
                    return None;
                }
                CommandResult::SwitchView { tab: _, unified } => {
                    self.show_unified_view = unified;
                    if let Some(prompt) = self.get_component_mut::<CommandPrompt>("command_prompt")
                    {
                        prompt.clear();
                    }
                    return None;
                }
                CommandResult::Quit => {
                    if let Err(e) = self.save_history() {
                        eprintln!("Warning: Failed to save command history: {}", e);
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

    pub fn handle_action(&mut self, action: Action) -> color_eyre::Result<()> {
        // Broadcast to all components - they handle what's relevant
        for component in self.components.values_mut() {
            let _ = component.update(action.clone());
        }

        // Handle app-level actions only
        match action {
            Action::ToggleView => {
                self.show_unified_view = !self.show_unified_view;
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
}
