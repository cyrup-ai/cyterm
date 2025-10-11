use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{
    action::Action,
    config::Config,
    types::{HistoryEntry, Mode},
    ui::{
        pseudo_terminal::{Cursor, PseudoTerminal},
        throbber::Throbber,
        util::rounded_border_set,
    },
};

pub struct UnifiedView {
    config: Config,
    action_tx: Option<UnboundedSender<Action>>,

    // Component-local state
    pub entries: Vec<HistoryEntry>,
    pub scroll_position: usize,
}

impl Default for UnifiedView {
    fn default() -> Self {
        Self {
            config: Config::default(),
            action_tx: None,
            entries: Vec::with_capacity(1000),
            scroll_position: 0,
        }
    }
}

impl UnifiedView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_entry(&mut self, entry: HistoryEntry) {
        self.entries.push(entry);
        // Auto-scroll to bottom when new entry is added
        if self.entries.len() > 10 {
            self.scroll_position = self.entries.len().saturating_sub(10);
        }
    }

    pub fn clear_entries(&mut self) {
        self.entries.clear();
        self.scroll_position = 0;
    }
}

impl Component for UnifiedView {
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
            Action::ScrollUp => {
                if self.scroll_position > 0 {
                    self.scroll_position -= 1;
                }
            }
            Action::ScrollDown => {
                self.scroll_position += 1;
            }
            Action::Clear => {
                self.clear_entries();
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Extract status styles from config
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

        let history_block = Block::default().style(Style::default().bg(Color::Black));
        let history_area = area;
        frame.render_widget(history_block, area);

        if !self.entries.is_empty() {
            let entries = self.entries.iter();
            let mut current_y = history_area.y;
            let max_y = history_area.y + history_area.height;

            let total_entries = self.entries.len();
            let entries_to_show = std::cmp::min(total_entries, history_area.height as usize);
            let effective_scroll = if total_entries > entries_to_show {
                self.scroll_position.min(total_entries - entries_to_show)
            } else {
                0
            };

            for entry in entries.skip(effective_scroll) {
                if current_y >= max_y {
                    break;
                }

                // Render command with prompt
                let prompt = "❯ ";
                let prompt_color = self
                    .config
                    .get_style(Mode::Command, "prompt_fg")
                    .and_then(|s| s.fg)
                    .unwrap_or(Color::Cyan);
                let normal_color = self
                    .config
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
                match entry.status.as_str() {
                    "Running" => {
                        let mut throbber = Throbber::new().style(running_style);
                        command_spans.push(Span::raw(" "));
                        command_spans.push(Span::styled(
                            throbber.current_frame().content,
                            running_style.add_modifier(Modifier::BOLD),
                        ));
                    }
                    "Completed" => {
                        command_spans.push(Span::styled(
                            " ✓",
                            completed_style.add_modifier(Modifier::BOLD),
                        ));
                    }
                    "Failed" => {
                        command_spans.push(Span::styled(
                            " ✗",
                            failed_style.add_modifier(Modifier::BOLD),
                        ));
                    }
                    "Cancelled" => {
                        command_spans.push(Span::styled(
                            " ⊗",
                            cancelled_style.add_modifier(Modifier::BOLD),
                        ));
                    }
                    _ => {}
                }

                let command_line = Line::from(command_spans);
                let command_rect = Rect {
                    x: area.x,
                    y: current_y,
                    width: area.width,
                    height: 1,
                };

                if current_y < max_y {
                    frame.render_widget(Paragraph::new(command_line), command_rect);
                    current_y += 1;
                }

                // Render output using PseudoTerminal if available
                if let Some(screen) = &entry.screen {
                    let output_height = std::cmp::min(
                        screen.contents().lines().count().max(3),
                        (max_y as usize).saturating_sub(current_y as usize),
                    );

                    let output_rect = Rect {
                        x: area.x + 2,
                        y: current_y,
                        width: area.width.saturating_sub(4),
                        height: output_height.max(3) as u16,
                    };

                    if output_rect.height > 0 && current_y < max_y {
                        let output_block = Block::default()
                            .borders(Borders::ALL)
                            .border_set(rounded_border_set())
                            .border_style(
                                Style::default().fg(ratatui::style::Color::Rgb(41, 44, 58)),
                            )
                            .style(Style::default().bg(ratatui::style::Color::Rgb(36, 38, 50)));

                        let terminal_style = self.config.get_style_or(
                            Mode::Command,
                            "terminal_output",
                            Style::default().bg(Color::Rgb(36, 38, 50)),
                        );

                        let cursor_style = self.config.get_style_or(
                            Mode::Command,
                            "terminal_cursor",
                            Style::default()
                                .bg(Color::Green)
                                .add_modifier(Modifier::RAPID_BLINK),
                        );

                        let pseudo_term = PseudoTerminal::new(screen)
                            .block(output_block)
                            .style(terminal_style)
                            .cursor(
                                Cursor::default()
                                    .symbol("▋")
                                    .style(cursor_style)
                                    .overlay_style(
                                        Style::default().add_modifier(Modifier::REVERSED),
                                    )
                                    .visibility(true),
                            );
                        frame.render_widget(pseudo_term, output_rect);
                        current_y += output_height as u16 + 1;
                    }
                } else if !entry.output.is_empty() {
                    // Fallback to plain text rendering
                    let output_lines: Vec<&str> = entry.output.lines().collect();
                    let output_height = output_lines
                        .len()
                        .min((max_y as usize).saturating_sub(current_y as usize));

                    if output_height > 0 {
                        let output_rect = Rect {
                            x: area.x + 2,
                            y: current_y,
                            width: area.width.saturating_sub(4),
                            height: output_height.max(3) as u16,
                        };

                        let output_block = Block::default()
                            .borders(Borders::ALL)
                            .border_set(rounded_border_set())
                            .border_style(
                                Style::default().fg(ratatui::style::Color::Rgb(41, 44, 58)),
                            )
                            .style(Style::default().bg(ratatui::style::Color::Rgb(36, 38, 50)));

                        let visible_output = output_lines
                            .iter()
                            .take((output_rect.height as usize).saturating_sub(2))
                            .copied()
                            .collect::<Vec<&str>>()
                            .join("\n");

                        let para = Paragraph::new(visible_output)
                            .block(output_block)
                            .alignment(Alignment::Left);

                        frame.render_widget(para, output_rect);
                        current_y += output_height as u16 + 1;
                    }
                }

                current_y += 1; // Blank line between entries
            }

            // Scrollbar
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

        Ok(())
    }

    crate::impl_component_as_any!(UnifiedView);
}
