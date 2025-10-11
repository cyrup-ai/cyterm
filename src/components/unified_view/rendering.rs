use ratatui::{prelude::*, widgets::*};

use crate::{
    config::Config,
    types::{HistoryEntry, Mode},
    ui::throbber::Throbber,
};

use super::output_rendering::OutputRenderer;

/// Status indicator styles
pub struct StatusStyles {
    pub running: Style,
    pub completed: Style,
    pub failed: Style,
    pub cancelled: Style,
}

/// Rendering utilities for the unified view
pub struct Renderer;

impl Renderer {
    /// Extract status styles from config for job status indicators
    #[inline]
    fn get_status_styles(config: &Config) -> StatusStyles {
        StatusStyles {
            running: config
                .get_style(Mode::Jobs, "job_running_fg")
                .unwrap_or_else(|| Style::default().fg(Color::Yellow)),
            completed: config
                .get_style(Mode::Jobs, "job_completed_fg")
                .unwrap_or_else(|| Style::default().fg(Color::Green)),
            failed: config
                .get_style(Mode::Jobs, "job_failed_fg")
                .unwrap_or_else(|| Style::default().fg(Color::Red)),
            cancelled: config
                .get_style(Mode::Jobs, "job_cancelled_fg")
                .unwrap_or_else(|| Style::default().fg(ratatui::style::Color::Gray)),
        }
    }

    /// Render all history entries with scrolling support
    pub fn render_entries(
        frame: &mut Frame,
        area: Rect,
        entries: &[HistoryEntry],
        effective_scroll: usize,
        config: &Config,
    ) -> color_eyre::Result<()> {
        let history_block = Block::default().style(Style::default().bg(Color::Black));
        frame.render_widget(history_block, area);

        if entries.is_empty() {
            return Ok(());
        }

        let status_styles = Self::get_status_styles(config);
        let mut current_y = area.y;
        let max_y = area.y + area.height;

        for entry in entries.iter().skip(effective_scroll) {
            if current_y >= max_y {
                break;
            }

            // Render command line with status
            current_y = Self::render_command_line(
                frame,
                area,
                current_y,
                max_y,
                entry,
                &status_styles,
                config,
            );

            // Render output (PseudoTerminal or plain text)
            current_y = OutputRenderer::render(frame, area, current_y, max_y, entry, config)?;

            // Blank line between entries
            current_y = current_y.saturating_add(1);
        }

        Ok(())
    }

    /// Render a command line with prompt and status indicator
    fn render_command_line(
        frame: &mut Frame,
        area: Rect,
        current_y: u16,
        max_y: u16,
        entry: &HistoryEntry,
        status_styles: &StatusStyles,
        config: &Config,
    ) -> u16 {
        if current_y >= max_y {
            return current_y;
        }

        let prompt = "❯ ";
        let prompt_color = config
            .get_style(Mode::Command, "prompt_fg")
            .and_then(|s| s.fg)
            .unwrap_or(Color::Cyan);
        let normal_color = config
            .get_style(Mode::Home, "normal")
            .and_then(|s| s.fg)
            .unwrap_or(Color::White);

        let mut command_spans = vec![
            Span::styled(
                prompt,
                Style::default()
                    .fg(prompt_color)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                &entry.command,
                Style::default()
                    .fg(normal_color)
                    .add_modifier(Modifier::ITALIC),
            ),
        ];

        // Add status indicator
        Self::add_status_indicator(&mut command_spans, &entry.status, status_styles);

        let command_line = Line::from(command_spans);
        let command_rect = Rect {
            x: area.x,
            y: current_y,
            width: area.width,
            height: 1,
        };

        frame.render_widget(Paragraph::new(command_line), command_rect);
        current_y.saturating_add(1)
    }

    /// Add status indicator to command spans
    #[inline]
    fn add_status_indicator(spans: &mut Vec<Span<'_>>, status: &str, styles: &StatusStyles) {
        match status {
            "Running" => {
                let mut throbber = Throbber::new().style(styles.running);
                spans.push(Span::raw(" "));
                spans.push(Span::styled(
                    throbber.current_frame().content,
                    styles.running.add_modifier(Modifier::BOLD),
                ));
            }
            "Completed" => {
                spans.push(Span::styled(
                    " ✓",
                    styles.completed.add_modifier(Modifier::BOLD),
                ));
            }
            "Failed" => {
                spans.push(Span::styled(
                    " ✗",
                    styles.failed.add_modifier(Modifier::BOLD),
                ));
            }
            "Cancelled" => {
                spans.push(Span::styled(
                    " ⊗",
                    styles.cancelled.add_modifier(Modifier::BOLD),
                ));
            }
            _ => {}
        }
    }

    /// Render scrollbar for navigation feedback
    pub fn render_scrollbar(
        frame: &mut Frame,
        area: Rect,
        total_entries: usize,
        effective_scroll: usize,
    ) {
        let scrollbar = Scrollbar::default()
            .orientation(ScrollbarOrientation::VerticalRight)
            .thumb_symbol("█")
            .thumb_style(Style::default().fg(Color::Gray));

        frame.render_stateful_widget(
            scrollbar,
            area,
            &mut ScrollbarState::default()
                .content_length(total_entries)
                .position(effective_scroll),
        );
    }
}
