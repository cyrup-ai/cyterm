use color_eyre::Result;
use crossterm::event::KeyEvent;
use ratatui::prelude::{Constraint, Direction, Frame, Layout, Rect};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{debug, info};

use std::collections::VecDeque;

use crate::{
    action::Action,
    components::{
        command_prompt::CommandPrompt, fps::FpsCounter, help_view::HelpView, job_view::JobView,
        output_view::OutputView, status_bar::StatusBar, unified_view::UnifiedView, Component,
    },
    config::Config,
    // executor, // Commented out unused import
    message::CommandOutput,
    tui::{Event, Tui},
    types::{CommandHistory, HistoryEntry, JobInfo},
};

pub struct App {
    config: Config,
    tick_rate: f64,
    frame_rate: f64,
    components: Vec<Box<dyn Component>>,
    should_quit: bool,
    should_suspend: bool,
    mode: Mode,
    last_tick_key_events: Vec<KeyEvent>,
    action_tx: mpsc::UnboundedSender<Action>,
    action_rx: mpsc::UnboundedReceiver<Action>,

    // Command state
    command_history: CommandHistory,

    // Job state
    jobs: VecDeque<JobInfo>,
    selected_job_index: Option<usize>,
    
    // View state
    entries: Vec<HistoryEntry>,
    scroll_position: usize,
    output_scroll: usize,
    show_unified_view: bool,

    // Command execution
    cmd_tx: mpsc::UnboundedSender<CommandOutput>,
    cmd_rx: mpsc::UnboundedReceiver<CommandOutput>,
}

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Home,
    Command,
    Jobs,
}

impl App {
    pub fn new(tick_rate: f64, frame_rate: f64) -> Result<Self> {
        let (action_tx, action_rx) = mpsc::unbounded_channel();
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();

        // Create components
        let components: Vec<Box<dyn Component>> = vec![
            Box::new(FpsCounter::default()),
            Box::new(CommandPrompt::new()),
            Box::new(OutputView::new()),
            Box::new(JobView::new()),
            Box::new(StatusBar::new()),
            Box::new(UnifiedView::new()),
            Box::new(HelpView::new()),
        ];

        Ok(Self {
            tick_rate,
            frame_rate,
            components,
            should_quit: false,
            should_suspend: false,
            config: Config::new()?,
            mode: Mode::Command, // Start in Command mode
            last_tick_key_events: Vec::new(),
            action_tx,
            action_rx,
            command_history: CommandHistory::new(1000),
            jobs: VecDeque::with_capacity(100),
            selected_job_index: None,
            entries: Vec::new(),
            scroll_position: 0,
            output_scroll: 0,
            show_unified_view: true,
            cmd_tx,
            cmd_rx,
        })
    }

    pub async fn run(&mut self) -> Result<()> {
        let mut tui = Tui::new()?
            // .mouse(true) // uncomment this line to enable mouse support
            .tick_rate(self.tick_rate)
            .frame_rate(self.frame_rate);
        tui.enter()?;

        for component in self.components.iter_mut() {
            component.register_action_handler(self.action_tx.clone())?;
        }
        for component in self.components.iter_mut() {
            component.register_config_handler(self.config.clone())?;
        }
        for component in self.components.iter_mut() {
            component.init(tui.size()?)?;
        }

        let action_tx = self.action_tx.clone();
        loop {
            self.handle_events(&mut tui).await?;
            self.handle_actions(&mut tui)?;
            if self.should_suspend {
                tui.suspend()?;
                action_tx.send(Action::Resume)?;
                action_tx.send(Action::ClearScreen)?;
                // tui.mouse(true);
                tui.enter()?;
            } else if self.should_quit {
                tui.stop()?;
                break;
            }
        }
        tui.exit()?;
        Ok(())
    }

    async fn handle_events(&mut self, tui: &mut Tui) -> Result<()> {
        let Some(event) = tui.next_event().await else {
            return Ok(());
        };
        let action_tx = self.action_tx.clone();
        match event {
            Event::Quit => action_tx.send(Action::Quit)?,
            Event::Tick => action_tx.send(Action::Tick)?,
            Event::Render => action_tx.send(Action::Render)?,
            Event::Resize(x, y) => action_tx.send(Action::Resize(x, y))?,
            Event::Key(key) => self.handle_key_event(key)?,
            _ => {}
        }
        for component in self.components.iter_mut() {
            if let Some(action) = component.handle_events(Some(event.clone()))? {
                action_tx.send(action)?;
            }
        }
        Ok(())
    }

    fn handle_key_event(&mut self, key: KeyEvent) -> Result<()> {
        let action_tx = self.action_tx.clone();
        let Some(keymap) = self.config.keybindings.get(&self.mode) else {
            return Ok(());
        };
        match keymap.get(&vec![key]) {
            Some(action) => {
                info!("Got action: {action:?}");
                action_tx.send(action.clone())?;
            }
            _ => {
                // If the key was not handled as a single key action,
                // then consider it for multi-key combinations.
                self.last_tick_key_events.push(key);

                // Check for multi-key combinations
                if let Some(action) = keymap.get(&self.last_tick_key_events) {
                    info!("Got action: {action:?}");
                    action_tx.send(action.clone())?;
                }
            }
        }
        Ok(())
    }

    fn handle_actions(&mut self, tui: &mut Tui) -> Result<()> {
        // Handle command output messages
        self.handle_command_output()?;

        // Handle app actions
        while let Ok(action) = self.action_rx.try_recv() {
            if action != Action::Tick && action != Action::Render {
                debug!("{action:?}");
            }
            match action {
                Action::Tick => {
                    self.last_tick_key_events.drain(..);
                }
                Action::Quit => self.should_quit = true,
                Action::Suspend => self.should_suspend = true,
                Action::Resume => self.should_suspend = false,
                Action::ClearScreen => tui.terminal.clear()?,
                Action::Resize(w, h) => self.handle_resize(tui, w, h)?,
                Action::Render => self.render(tui)?,
                Action::CommandMode => {
                    self.mode = Mode::Command;
                    self.update_status_bar();
                }
                Action::JobsMode => {
                    self.mode = Mode::Jobs;
                    self.update_status_bar();
                }
                Action::ToggleView => {
                    self.show_unified_view = !self.show_unified_view;
                }
                Action::HistoryPrev => {
                    self.history_prev()?;
                }
                Action::HistoryNext => {
                    self.history_next()?;
                }
                Action::RunCommand(ref cmd) => {
                    self.execute_command(cmd.clone())?;
                }
                _ => {}
            }

            // Update components
            for component in self.components.iter_mut() {
                let action_clone = action.clone();
                if let Some(action) = component.update(action_clone)? {
                    self.action_tx.send(action)?
                };
            }
        }

        Ok(())
    }

    /// Process command output messages
    fn handle_command_output(&mut self) -> Result<()> {
        while let Ok(message) = self.cmd_rx.try_recv() {
            match message {
                CommandOutput::Started(id, label, command) => {
                    // Add to job history
                    self.add_job(id.clone(), label, command.clone());

                    // Add to unified view entries
                    self.add_entry(command, String::new(), "Running".to_string());

                    // Reset scroll position to see newest command
                    self.scroll_position = 0;
                }
                CommandOutput::Output(id, output) => {
                    // Update job history
                    self.update_job(&id, "Running".to_string(), output.clone());

                    // Update the last entry
                    if let Some(entry) = self.entries.last_mut() {
                        entry.output = output;
                    }
                }
                CommandOutput::Completed(id, status) => {
                    // Get the job output
                    let job_output = self
                        .jobs
                        .iter()
                        .find(|j| j.id == id)
                        .map(|j| j.output.clone())
                        .unwrap_or_default();

                    // Update job history
                    self.update_job(&id, status.clone(), job_output.clone());

                    // Update the last entry
                    if let Some(entry) = self.entries.last_mut() {
                        entry.status = status;
                        entry.output = job_output;
                    }
                }
            }
        }

        Ok(())
    }

    /// Add a job to the history
    fn add_job(&mut self, id: String, label: String, command: String) {
        // Limit history size
        if self.jobs.len() >= 100 {
            self.jobs.pop_front();
        }

        self.jobs.push_back(JobInfo {
            id,
            label,
            command,
            status: "Running".to_string(),
            output: String::new(),
            start_time: std::time::Instant::now(),
        });

        // Update JobView component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<JobView>().is_some())
        {
            if let Some(job_view) = component.as_any_mut().downcast_mut::<JobView>() {
                let job = self.jobs.back().unwrap();
                job_view.add_job(
                    job.id.clone(),
                    job.label.clone(),
                    job.command.clone(),
                    job.output.clone(),
                );
            }
        }

        // Update active jobs count in status bar
        self.update_status_bar();
    }

    /// Update an existing job
    fn update_job(&mut self, id: &str, status: String, output: String) {
        for job in &mut self.jobs {
            if job.id == id {
                job.status = status.clone();
                job.output = output.clone();
                break;
            }
        }

        // Update JobView component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<JobView>().is_some())
        {
            if let Some(job_view) = component.as_any_mut().downcast_mut::<JobView>() {
                job_view.update_job(id, status, output);
            }
        }

        // Update active jobs count in status bar
        self.update_status_bar();
    }

    /// Add an entry to the unified view
    fn add_entry(&mut self, command: String, output: String, status: String) {
        // Add to unified view component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<UnifiedView>().is_some())
        {
            if let Some(unified_view) = component.as_any_mut().downcast_mut::<UnifiedView>() {
                unified_view.add_entry(command.clone(), output.clone(), status.clone());
            }
        }

        // Add to output view component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<OutputView>().is_some())
        {
            if let Some(output_view) = component.as_any_mut().downcast_mut::<OutputView>() {
                output_view.add_entry(command.clone(), output.clone(), status.clone());
            }
        }

        // Add to internal entries list
        self.entries.push(HistoryEntry {
            command,
            output,
            status,
            highlighted_output: None,
        });
    }

    /// Execute a command
    fn execute_command(&mut self, command: String) -> Result<()> {
        // Add to command history
        self.command_history.add(command.clone());

        // Execute the command
        tokio::spawn(crate::executor::execute_command(
            command,
            self.cmd_tx.clone(),
        ));

        Ok(())
    }

    /// Move to previous command in history
    fn history_prev(&mut self) -> Result<()> {
        // Get the command prompt component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<CommandPrompt>().is_some())
        {
            if let Some(cmd_prompt) = component.as_any_mut().downcast_mut::<CommandPrompt>() {
                let mut text = cmd_prompt.command_text().to_string();
                self.command_history.previous(&mut text);

                // Clear and set the new text
                cmd_prompt.clear();
                for c in text.chars() {
                    cmd_prompt.insert_char(c);
                }
            }
        }

        Ok(())
    }

    /// Move to next command in history
    fn history_next(&mut self) -> Result<()> {
        // Get the command prompt component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<CommandPrompt>().is_some())
        {
            if let Some(cmd_prompt) = component.as_any_mut().downcast_mut::<CommandPrompt>() {
                let mut text = cmd_prompt.command_text().to_string();
                self.command_history.next(&mut text);

                // Clear and set the new text
                cmd_prompt.clear();
                for c in text.chars() {
                    cmd_prompt.insert_char(c);
                }
            }
        }

        Ok(())
    }

    /// Update status bar with current mode and active jobs
    fn update_status_bar(&mut self) {
        // Count active jobs
        let active_jobs = self.jobs.iter().filter(|j| j.status == "Running").count();

        // Update status bar component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<StatusBar>().is_some())
        {
            if let Some(status_bar) = component.as_any_mut().downcast_mut::<StatusBar>() {
                status_bar.set_mode(self.mode);
                status_bar.set_active_jobs(active_jobs);
            }
        }
    }

    fn handle_resize(&mut self, tui: &mut Tui, w: u16, h: u16) -> Result<()> {
        tui.resize(Rect::new(0, 0, w, h))?;
        self.render(tui)?;
        Ok(())
    }

    fn render(&mut self, tui: &mut Tui) -> Result<()> {
        tui.draw(|frame| {
            // Set up the layout based on current mode and view
            let layout = self.create_layout(frame.area());

            match self.mode {
                Mode::Home => {
                    // Home mode - no specific layout
                    for component in self.components.iter_mut() {
                        if let Err(err) = component.draw(frame, frame.area()) {
                            let _ = self
                                .action_tx
                                .send(Action::Error(format!("Failed to draw: {:?}", err)));
                        }
                    }
                }
                Mode::Command => {
                    if self.show_unified_view {
                        // Unified view layout
                        self.draw_unified_view(frame, layout.clone());
                    } else {
                        // Command and output split layout
                        self.draw_command_output_view(frame, layout.clone());
                    }

                    // Always draw status bar
                    self.draw_status_bar(frame, layout.clone());

                    // Draw help view if needed
                    self.draw_help_view(frame, frame.area());
                }
                Mode::Jobs => {
                    // Job view layout
                    self.draw_job_view(frame, layout.clone());

                    // Always draw status bar
                    self.draw_status_bar(frame, layout.clone());

                    // Draw help view if needed
                    self.draw_help_view(frame, frame.area());
                }
            }
        })?;
        Ok(())
    }

    /// Create the layout based on current mode
    fn create_layout(&self, area: Rect) -> Vec<Rect> {
        match self.mode {
            Mode::Home => {
                // Home mode has no specific layout
                vec![area]
            }
            Mode::Command => {
                if self.show_unified_view {
                    // Unified view - main area and status bar
                    let split = Layout::default()
                        .direction(Direction::Vertical)
                        .constraints([Constraint::Min(1), Constraint::Length(1)])
                        .split(area);
                    split.to_vec()
                } else {
                    // Split into command, output, and status bar
                    let split = Layout::default()
                        .direction(Direction::Vertical)
                        .constraints([
                            Constraint::Min(1),
                            Constraint::Length(1),
                            Constraint::Length(1),
                        ])
                        .split(area);
                    split.to_vec()
                }
            }
            Mode::Jobs => {
                // Jobs mode - main area and status bar
                let split = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Min(1), Constraint::Length(1)])
                    .split(area);
                split.to_vec()
            }
        }
    }

    /// Draw the unified view
    fn draw_unified_view(&mut self, frame: &mut Frame, layout: Vec<Rect>) {
        // Draw unified view component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<UnifiedView>().is_some())
        {
            if let Err(err) = component.draw(frame, layout[0]) {
                let _ = self.action_tx.send(Action::Error(format!(
                    "Failed to draw unified view: {:?}",
                    err
                )));
            }
        }
    }

    /// Draw the command and output view
    fn draw_command_output_view(&mut self, frame: &mut Frame, layout: Vec<Rect>) {
        // Draw output view component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<OutputView>().is_some())
        {
            if let Err(err) = component.draw(frame, layout[0]) {
                let _ = self.action_tx.send(Action::Error(format!(
                    "Failed to draw output view: {:?}",
                    err
                )));
            }
        }

        // Draw command prompt component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<CommandPrompt>().is_some())
        {
            if let Err(err) = component.draw(frame, layout[1]) {
                let _ = self.action_tx.send(Action::Error(format!(
                    "Failed to draw command prompt: {:?}",
                    err
                )));
            }
        }
    }

    /// Draw the job view
    fn draw_job_view(&mut self, frame: &mut Frame, layout: Vec<Rect>) {
        // Draw job view component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<JobView>().is_some())
        {
            if let Err(err) = component.draw(frame, layout[0]) {
                let _ = self
                    .action_tx
                    .send(Action::Error(format!("Failed to draw job view: {:?}", err)));
            }
        }
    }

    /// Draw the status bar
    fn draw_status_bar(&mut self, frame: &mut Frame, layout: Vec<Rect>) {
        // Get status bar index
        let status_bar_idx = layout.len() - 1;

        // Draw status bar component
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<StatusBar>().is_some())
        {
            if let Err(err) = component.draw(frame, layout[status_bar_idx]) {
                let _ = self.action_tx.send(Action::Error(format!(
                    "Failed to draw status bar: {:?}",
                    err
                )));
            }
        }
    }

    /// Draw the help view if visible
    fn draw_help_view(&mut self, frame: &mut Frame, area: Rect) {
        // Find help view component and check if visible
        if let Some(component) = self
            .components
            .iter_mut()
            .find(|c| c.as_any().downcast_ref::<HelpView>().is_some())
        {
            if let Some(help_view) = component.as_any().downcast_ref::<HelpView>() {
                if help_view.is_visible() {
                    // Draw help view only if visible
                    if let Err(err) = component.draw(frame, area) {
                        let _ = self.action_tx.send(Action::Error(format!(
                            "Failed to draw help view: {:?}",
                            err
                        )));
                    }
                }
            }
        }
    }
}
