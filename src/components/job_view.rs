use color_eyre::Result;
use ratatui::{prelude::*, symbols, widgets::*};
use std::collections::HashMap;
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{
    action::Action,
    config::Config,
    types::{JobInfo, JobStatus, Mode},
    ui::{
        pseudo_terminal::{Cursor, PseudoTerminal},
        throbber::Throbber,
        util::rounded_border_set,
    },
};

pub struct JobView {
    config: Config,
    action_tx: Option<UnboundedSender<Action>>,

    // Component-local state (moved from App)
    pub jobs: HashMap<String, JobInfo>,
    pub job_order: Vec<String>,
    pub selected_job_index: Option<usize>,
    pub selected_tab: usize, // 0 = Jobs list, 1 = Output
    pub log_scroll: usize,
}

impl Default for JobView {
    fn default() -> Self {
        Self {
            config: Config::default(),
            action_tx: None,
            jobs: HashMap::new(),
            job_order: Vec::with_capacity(100),
            selected_job_index: None,
            selected_tab: 0,
            log_scroll: 0,
        }
    }
}

impl JobView {
    pub fn new() -> Self {
        Self::default()
    }

    // Business logic for job management
    pub fn add_job(&mut self, job: JobInfo) {
        let id = job.id.clone();
        const MAX_JOB_HISTORY: usize = 100;
        if self.job_order.len() >= MAX_JOB_HISTORY {
            if let Some(oldest_id) = self.job_order.first().cloned() {
                self.job_order.remove(0);
                self.jobs.remove(&oldest_id);
            }
        }
        self.job_order.push(id.clone());
        self.jobs.insert(id, job);
    }

    fn select_next_job(&mut self) {
        if self.job_order.is_empty() {
            return;
        }
        self.selected_job_index = match self.selected_job_index {
            Some(i) if i < self.job_order.len() - 1 => Some(i + 1),
            None => Some(0),
            _ => Some(0),
        };
    }

    fn select_prev_job(&mut self) {
        if self.job_order.is_empty() {
            return;
        }
        self.selected_job_index = match self.selected_job_index {
            Some(i) if i > 0 => Some(i - 1),
            Some(_) => Some(self.job_order.len() - 1),
            None => Some(self.job_order.len() - 1),
        };
    }

    fn get_jobs_ordered(&self) -> Vec<&JobInfo> {
        self.job_order
            .iter()
            .filter_map(|id| self.jobs.get(id))
            .collect()
    }
}

impl Component for JobView {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        match action {
            Action::HistoryPrev if self.selected_tab == 0 => {
                self.select_prev_job();
            }
            Action::HistoryNext if self.selected_tab == 0 => {
                self.select_next_job();
            }
            Action::ScrollUp if self.selected_tab == 1 => {
                if self.log_scroll > 0 {
                    self.log_scroll -= 1;
                }
            }
            Action::ScrollDown if self.selected_tab == 1 => {
                self.log_scroll += 1;
            }
            Action::ToggleTab => {
                self.selected_tab = (self.selected_tab + 1) % 2;
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Layout
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints([
                Constraint::Length(3), // Tabs
                Constraint::Min(5),    // Content
            ])
            .split(area);

        // Render tabs
        let tabs = vec!["Jobs", "Logs"];
        let tabs_widget = Tabs::new(tabs)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_set(rounded_border_set())
                    .border_style(
                        Style::default()
                            .fg(ratatui::style::Color::Rgb(28, 28, 28))
                            .add_modifier(Modifier::DIM),
                    )
                    .style(Style::default().bg(Color::Black)),
            )
            .select(self.selected_tab)
            .style(
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::DIM),
            )
            .highlight_style(
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            )
            .divider(symbols::line::VERTICAL);
        frame.render_widget(tabs_widget, layout[0]);

        // Render content based on selected tab
        match self.selected_tab {
            0 => self.draw_jobs_list(frame, layout[1])?,
            1 => self.draw_job_output(frame, layout[1])?,
            _ => {}
        }

        Ok(())
    }

    crate::impl_component_as_any!(JobView);
}

impl JobView {
    fn draw_jobs_list(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        let running_style = self
            .config
            .get_style(Mode::Jobs, "job_running_fg")
            .unwrap_or_else(|| Style::default().fg(Color::Yellow));
        let completed_style = self
            .config
            .get_style(Mode::Jobs, "job_completed_fg")
            .unwrap_or_else(|| Style::default().fg(Color::Green));
        let failed_style = self
            .config
            .get_style(Mode::Jobs, "job_failed_fg")
            .unwrap_or_else(|| Style::default().fg(Color::Red));
        let cancelled_style = self
            .config
            .get_style(Mode::Jobs, "job_cancelled_fg")
            .unwrap_or_else(|| Style::default().fg(ratatui::style::Color::Gray));

        let rounded_border = rounded_border_set();
        let content_block = Block::default()
            .borders(Borders::ALL)
            .border_set(rounded_border)
            .border_style(Style::default().fg(ratatui::style::Color::Rgb(28, 28, 28)))
            .style(Style::default().bg(Color::Black))
            .title("Job History")
            .title_style(self.config.get_style_or(
                Mode::Jobs,
                "title_fg",
                Style::default().fg(Color::Cyan),
            ));
        let inner_area = content_block.inner(area);
        frame.render_widget(content_block, area);

        let jobs_ordered = self.get_jobs_ordered();
        if !jobs_ordered.is_empty() {
            let items: Vec<ListItem> = jobs_ordered
                .iter()
                .rev()
                .enumerate()
                .map(|(i, job)| {
                    use std::time::SystemTime;

                    let elapsed = SystemTime::now()
                        .duration_since(job.start_time)
                        .unwrap_or_default();

                    let status_style = match job.status {
                        JobStatus::Running => running_style,
                        JobStatus::Completed => completed_style.add_modifier(Modifier::BOLD),
                        JobStatus::Failed => failed_style.add_modifier(Modifier::BOLD),
                        JobStatus::Cancelled => cancelled_style.add_modifier(Modifier::BOLD),
                    };

                    let is_selected = self
                        .selected_job_index
                        .is_some_and(|idx| idx == jobs_ordered.len() - 1 - i);

                    let style = if is_selected {
                        status_style
                            .add_modifier(Modifier::BOLD)
                            .bg(Color::Rgb(68, 71, 90))
                    } else {
                        status_style
                    };

                    let mut display_text = format!(
                        "[{}] {} ({}s) - {}",
                        &job.id[..8.min(job.id.len())],
                        job.command,
                        elapsed.as_secs(),
                        job.status,
                    );

                    if job.status.is_running() {
                        let mut throbber = Throbber::new();
                        let frame = throbber.current_frame().content;
                        display_text = format!("{} {}", display_text, frame);
                    }

                    ListItem::new(display_text).style(style)
                })
                .collect();

            let list = List::new(items).highlight_style(
                Style::default()
                    .bg(Color::Rgb(68, 71, 90))
                    .add_modifier(Modifier::BOLD),
            );

            frame.render_widget(list, inner_area);
        } else {
            let msg = Paragraph::new("No jobs yet. Enter a command to start.")
                .style(Style::default().fg(Color::Gray))
                .alignment(Alignment::Center);
            frame.render_widget(msg, inner_area);
        }

        Ok(())
    }

    fn draw_job_output(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        let rounded_border = rounded_border_set();
        let content_block = Block::default()
            .borders(Borders::ALL)
            .border_set(rounded_border)
            .border_style(Style::default().fg(ratatui::style::Color::Rgb(28, 28, 28)))
            .style(Style::default().bg(Color::Black))
            .title("Job Output")
            .title_style(self.config.get_style_or(
                Mode::Jobs,
                "title_fg",
                Style::default().fg(Color::Cyan),
            ));
        let inner_area = content_block.inner(area);
        frame.render_widget(content_block, area);

        if let Some(selected_idx) = self.selected_job_index {
            let jobs_ordered = self.get_jobs_ordered();
            if let Some(job) = jobs_ordered.get(selected_idx) {
                if let Some(screen) = &job.current_screen {
                    let (terminal_style, cursor_style, cursor_visible) = match job.status {
                        JobStatus::Running => (
                            self.config.get_style_or(
                                Mode::Jobs,
                                "running_terminal",
                                Style::default().bg(Color::Black),
                            ),
                            self.config.get_style_or(
                                Mode::Jobs,
                                "running_cursor",
                                Style::default()
                                    .bg(Color::Green)
                                    .add_modifier(Modifier::RAPID_BLINK),
                            ),
                            true,
                        ),
                        JobStatus::Completed => (
                            self.config.get_style_or(
                                Mode::Jobs,
                                "completed_terminal",
                                Style::default().bg(Color::Black).fg(Color::Gray),
                            ),
                            self.config.get_style_or(
                                Mode::Jobs,
                                "completed_cursor",
                                Style::default().bg(Color::Gray),
                            ),
                            false,
                        ),
                        JobStatus::Failed => (
                            self.config.get_style_or(
                                Mode::Jobs,
                                "failed_terminal",
                                Style::default().bg(Color::Black),
                            ),
                            self.config.get_style_or(
                                Mode::Jobs,
                                "failed_cursor",
                                Style::default().bg(Color::Red),
                            ),
                            false,
                        ),
                        JobStatus::Cancelled => (
                            self.config.get_style_or(
                                Mode::Jobs,
                                "cancelled_terminal",
                                Style::default().bg(Color::Black),
                            ),
                            self.config.get_style_or(
                                Mode::Jobs,
                                "cancelled_cursor",
                                Style::default().bg(Color::Yellow),
                            ),
                            false,
                        ),
                    };

                    let pseudo_term = PseudoTerminal::new(screen).style(terminal_style).cursor(
                        Cursor::default()
                            .symbol("█")
                            .style(cursor_style)
                            .overlay_style(Style::default().add_modifier(Modifier::REVERSED))
                            .visibility(cursor_visible),
                    );
                    frame.render_widget(pseudo_term, inner_area);
                } else if !job.output.is_empty() {
                    let para = Paragraph::new(job.output.as_str())
                        .wrap(Wrap { trim: false })
                        .scroll((self.log_scroll as u16, 0));
                    frame.render_widget(para, inner_area);
                } else {
                    let msg = Paragraph::new("No output yet...")
                        .style(Style::default().fg(Color::Gray))
                        .alignment(Alignment::Center);
                    frame.render_widget(msg, inner_area);
                }
            }
        } else {
            let msg = Paragraph::new("Select a job to view its output")
                .style(Style::default().fg(Color::Gray))
                .alignment(Alignment::Center);
            frame.render_widget(msg, inner_area);
        }

        Ok(())
    }
}
