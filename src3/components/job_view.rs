use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use std::collections::VecDeque;
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{action::Action, config::Config, types::JobInfo};

/// Job view component showing running and completed jobs
pub struct JobView {
    command_tx: Option<UnboundedSender<Action>>,
    config: Config,
    jobs: VecDeque<JobInfo>,
    selected_job_index: Option<usize>,
    output_scroll: usize,
    max_jobs: usize,
}

impl Default for JobView {
    fn default() -> Self {
        Self {
            command_tx: None,
            config: Config::default(),
            jobs: VecDeque::with_capacity(100),
            selected_job_index: None,
            output_scroll: 0,
            max_jobs: 100,
        }
    }
}

impl JobView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a new job to the history
    pub fn add_job(&mut self, id: String, label: String, command: String, output: String) {
        // Limit job history size
        if self.jobs.len() >= self.max_jobs {
            self.jobs.pop_front();
        }

        self.jobs.push_back(JobInfo {
            id,
            label,
            command,
            status: "Running".to_string(),
            output,
            start_time: std::time::Instant::now(),
        });

        // Select the new job if none is selected
        if self.selected_job_index.is_none() {
            self.selected_job_index = Some(self.jobs.len() - 1);
        }
    }

    /// Update an existing job's output
    pub fn update_job(&mut self, id: &str, status: String, output: String) {
        for job in &mut self.jobs {
            if job.id == id {
                job.status = status;
                job.output = output;
                break;
            }
        }
    }

    /// Select the next job
    pub fn select_next_job(&mut self) {
        if self.jobs.is_empty() {
            return;
        }

        self.selected_job_index = match self.selected_job_index {
            Some(i) if i < self.jobs.len() - 1 => Some(i + 1),
            None => Some(0),
            _ => Some(0),
        };

        // Reset output scroll when changing jobs
        self.output_scroll = 0;
    }

    /// Select the previous job
    pub fn select_prev_job(&mut self) {
        if self.jobs.is_empty() {
            return;
        }

        self.selected_job_index = match self.selected_job_index {
            Some(i) if i > 0 => Some(i - 1),
            Some(_) => Some(self.jobs.len() - 1),
            None => Some(self.jobs.len() - 1),
        };

        // Reset output scroll when changing jobs
        self.output_scroll = 0;
    }

    /// Scroll the output view up
    pub fn scroll_up(&mut self) {
        self.output_scroll = self.output_scroll.saturating_add(1);
    }

    /// Scroll the output view down
    pub fn scroll_down(&mut self) {
        self.output_scroll = self.output_scroll.saturating_sub(1);
    }
}

impl Component for JobView {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> Result<()> {
        self.command_tx = Some(tx);
        Ok(())
    }

    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        match action {
            Action::JobNext => {
                self.select_next_job();
            }
            Action::JobPrev => {
                self.select_prev_job();
            }
            Action::ScrollUp => {
                self.scroll_up();
            }
            Action::ScrollDown => {
                self.scroll_down();
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // If there are no jobs, display a message
        if self.jobs.is_empty() {
            let message = Paragraph::new("No jobs to display.")
                .alignment(Alignment::Center)
                .style(Style::default().fg(Color::White));
            frame.render_widget(message, area);
            return Ok(());
        }

        // Split the area into a job list and job details
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
            .split(area);

        // Get styles from config
        let normal_style = Style::default().fg(Color::White);
        let selected_style = self
            .config
            .styles
            .get(&crate::app::Mode::Jobs)
            .and_then(|styles| styles.get("selected_job_bg"))
            .copied()
            .unwrap_or_else(|| Style::default().bg(Color::Cyan).fg(Color::Black));

        let running_style = self
            .config
            .styles
            .get(&crate::app::Mode::Jobs)
            .and_then(|styles| styles.get("job_running_fg"))
            .copied()
            .unwrap_or_else(|| Style::default().fg(Color::Yellow));

        let completed_style = self
            .config
            .styles
            .get(&crate::app::Mode::Jobs)
            .and_then(|styles| styles.get("job_completed_fg"))
            .copied()
            .unwrap_or_else(|| Style::default().fg(Color::Green));

        let failed_style = self
            .config
            .styles
            .get(&crate::app::Mode::Jobs)
            .and_then(|styles| styles.get("job_failed_fg"))
            .copied()
            .unwrap_or_else(|| Style::default().fg(Color::Red));

        // Create the job list items
        let items: Vec<ListItem> = self
            .jobs
            .iter()
            .enumerate()
            .map(|(_i, job)| {
                // Choose style based on job status
                let style = if job.status == "Running" {
                    running_style
                } else if job.status.contains("Failed") {
                    failed_style
                } else {
                    completed_style
                };

                // Create the list item with job info
                let content = Line::from(vec![
                    Span::styled(format!("[{}] ", job.status), style),
                    Span::raw(job.command.clone()),
                ]);

                ListItem::new(content)
            })
            .collect();

        // Create the list widget with a border
        let jobs_list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title("Jobs"))
            .highlight_style(selected_style)
            .highlight_symbol(">> ");

        // Render the job list
        let state = &mut ListState::default();
        if let Some(selected) = self.selected_job_index {
            state.select(Some(selected));
        }

        frame.render_stateful_widget(jobs_list, chunks[0], state);

        // Render the job details if a job is selected
        if let Some(selected) = self.selected_job_index {
            if let Some(job) = self.jobs.get(selected) {
                // Job details area with border and title
                let details_block = Block::default()
                    .borders(Borders::ALL)
                    .title(format!("Job Details: {}", job.command));

                // Split lines and handle scrolling
                let output_lines: Vec<&str> = job.output.lines().collect();
                let scroll_max = output_lines
                    .len()
                    .saturating_sub(chunks[1].height as usize - 4);
                let scroll = self.output_scroll.min(scroll_max);

                // Create text with scrolled lines
                let visible_lines = output_lines
                    .iter()
                    .skip(scroll)
                    .take((chunks[1].height - 4) as usize);

                let mut text = vec![
                    Line::from(vec![Span::raw(format!("Command: {}", job.command))]),
                    Line::from(vec![Span::raw(format!("Status: {}", job.status))]),
                    Line::from(vec![Span::raw("Output:")]),
                    Line::from(vec![Span::raw("")]),
                ];

                // Add output lines with appropriate styling
                for line in visible_lines {
                    let style = if line.contains("ERROR:") {
                        failed_style
                    } else {
                        normal_style
                    };

                    text.push(Line::from(Span::styled(*line, style)));
                }

                // Create paragraph with the text
                let details = Paragraph::new(text)
                    .block(details_block)
                    .wrap(Wrap { trim: false });

                frame.render_widget(details, chunks[1]);
            }
        } else {
            // No job selected message
            let message = Paragraph::new("Select a job to view details")
                .alignment(Alignment::Center)
                .block(Block::default().borders(Borders::ALL).title("Job Details"));

            frame.render_widget(message, chunks[1]);
        }

        Ok(())
    }

    // Implement as_any and as_any_mut methods
    crate::impl_component_as_any!(JobView);
}
