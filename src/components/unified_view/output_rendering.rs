use ratatui::{prelude::*, widgets::*};

use crate::{
    config::Config,
    types::{HistoryEntry, Mode},
    ui::{
        pseudo_terminal::{Cursor, PseudoTerminal},
        util::rounded_border_set,
    },
};

/// Output rendering utilities for terminal and plain text
pub struct OutputRenderer;

impl OutputRenderer {
    /// Render output using PseudoTerminal if available, otherwise plain text
    pub fn render(
        frame: &mut Frame,
        area: Rect,
        current_y: u16,
        max_y: u16,
        entry: &HistoryEntry,
        config: &Config,
    ) -> color_eyre::Result<u16> {
        if let Some(screen) = &entry.screen {
            Self::render_pseudo_terminal(frame, area, current_y, max_y, screen, config)
        } else if !entry.output.is_empty() {
            Ok(Self::render_plain_text(
                frame,
                area,
                current_y,
                max_y,
                &entry.output,
            ))
        } else {
            Ok(current_y)
        }
    }

    /// Render output using PseudoTerminal widget
    fn render_pseudo_terminal(
        frame: &mut Frame,
        area: Rect,
        current_y: u16,
        max_y: u16,
        screen: &vt100::Screen,
        config: &Config,
    ) -> color_eyre::Result<u16> {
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

        if output_rect.height == 0 || current_y >= max_y {
            return Ok(current_y);
        }

        let output_block = Self::create_output_block();
        let terminal_style = config.get_style_or(
            Mode::Command,
            "terminal_output",
            Style::default().bg(Color::Rgb(36, 38, 50)),
        );
        let cursor_style = config.get_style_or(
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
                    .overlay_style(Style::default().add_modifier(Modifier::REVERSED))
                    .visibility(true),
            );

        frame.render_widget(pseudo_term, output_rect);
        Ok(current_y
            .saturating_add(output_height as u16)
            .saturating_add(1))
    }

    /// Render output as plain text with border
    fn render_plain_text(
        frame: &mut Frame,
        area: Rect,
        current_y: u16,
        max_y: u16,
        output: &str,
    ) -> u16 {
        let output_lines: Vec<&str> = output.lines().collect();
        let output_height = output_lines
            .len()
            .min((max_y as usize).saturating_sub(current_y as usize));

        if output_height == 0 {
            return current_y;
        }

        let output_rect = Rect {
            x: area.x + 2,
            y: current_y,
            width: area.width.saturating_sub(4),
            height: output_height.max(3) as u16,
        };

        let output_block = Self::create_output_block();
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
        current_y
            .saturating_add(output_height as u16)
            .saturating_add(1)
    }

    /// Create consistent output block styling
    #[inline]
    fn create_output_block() -> Block<'static> {
        Block::default()
            .borders(Borders::ALL)
            .border_set(rounded_border_set())
            .border_style(Style::default().fg(ratatui::style::Color::Rgb(41, 44, 58)))
            .style(Style::default().bg(ratatui::style::Color::Rgb(36, 38, 50)))
    }
}
