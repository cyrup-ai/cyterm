use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use tokio::sync::mpsc::UnboundedSender;

use super::Component;
use crate::{action::Action, app::Mode, config::Config};

/// Help view component showing keyboard shortcuts and commands
pub struct HelpView {
    command_tx: Option<UnboundedSender<Action>>,
    config: Config,
    current_mode: Mode,
    visible: bool,
}

impl Default for HelpView {
    fn default() -> Self {
        Self {
            command_tx: None,
            config: Config::default(),
            current_mode: Mode::Home,
            visible: false,
        }
    }
}

impl HelpView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the current mode
    pub fn set_mode(&mut self, mode: Mode) {
        self.current_mode = mode;
    }

    /// Toggle visibility
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }

    /// Check if the help view is visible
    pub fn is_visible(&self) -> bool {
        self.visible
    }
}

impl Component for HelpView {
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
            Action::Help => {
                self.toggle();
            }
            Action::CommandMode => {
                self.current_mode = Mode::Command;
            }
            Action::JobsMode => {
                self.current_mode = Mode::Jobs;
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        // Only draw if visible
        if !self.visible {
            return Ok(());
        }

        // Get styles from config
        let title_style = self
            .config
            .styles
            .get(&self.current_mode)
            .and_then(|styles| styles.get("title_fg"))
            .copied()
            .unwrap_or_else(|| Style::default().fg(Color::Green));

        let normal_style = Style::default().fg(Color::White);
        let key_style = Style::default().fg(Color::Cyan);

        // Create help text based on current mode
        let help_title = match self.current_mode {
            Mode::Home => "Home Mode Help",
            Mode::Command => "Command Mode Help",
            Mode::Jobs => "Jobs Mode Help",
        };

        // Create help text lines
        let mut text = vec![];

        // General commands
        text.push(Line::from(Span::styled("General Commands:", title_style)));
        text.push(Line::from(vec![
            Span::styled("q", key_style),
            Span::raw(": Quit the application"),
        ]));
        text.push(Line::from(vec![
            Span::styled("?", key_style),
            Span::raw(": Toggle this help view"),
        ]));
        text.push(Line::from(vec![
            Span::styled("Ctrl+l", key_style),
            Span::raw(": Clear the screen"),
        ]));

        // Mode-specific commands
        text.push(Line::from(Span::raw("")));

        match self.current_mode {
            Mode::Home => {
                text.push(Line::from(Span::styled("Home Mode Commands:", title_style)));
                text.push(Line::from(
                    "The home mode is a basic starting point. Press any key to enter command mode.",
                ));
            }
            Mode::Command => {
                text.push(Line::from(Span::styled(
                    "Command Mode Commands:",
                    title_style,
                )));
                text.push(Line::from(vec![
                    Span::styled("Enter", key_style),
                    Span::raw(": Execute the current command"),
                ]));
                text.push(Line::from(vec![
                    Span::styled("↑/↓", key_style),
                    Span::raw(": Navigate command history"),
                ]));
                text.push(Line::from(vec![
                    Span::styled("Tab", key_style),
                    Span::raw(": Complete command"),
                ]));
                text.push(Line::from(vec![
                    Span::styled("Ctrl+t", key_style),
                    Span::raw(": Toggle between unified view and job view"),
                ]));
            }
            Mode::Jobs => {
                text.push(Line::from(Span::styled("Jobs Mode Commands:", title_style)));
                text.push(Line::from(vec![
                    Span::styled("↑/↓", key_style),
                    Span::raw(": Select previous/next job"),
                ]));
                text.push(Line::from(vec![
                    Span::styled("Ctrl+↑/↓", key_style),
                    Span::raw(": Scroll job output"),
                ]));
                text.push(Line::from(vec![
                    Span::styled("Esc", key_style),
                    Span::raw(": Return to command mode"),
                ]));
                text.push(Line::from(vec![
                    Span::styled("Ctrl+t", key_style),
                    Span::raw(": Toggle between unified view and job view"),
                ]));
            }
        }

        // Calculate the help box size and position
        let width = 60u16.min(area.width.saturating_sub(4));
        let height = (text.len() as u16 + 2).min(area.height.saturating_sub(4));

        let x = (area.width.saturating_sub(width)) / 2;
        let y = (area.height.saturating_sub(height)) / 2;

        let help_area = Rect::new(x, y, width, height);

        // Create a paragraph with the help text
        let help = Paragraph::new(text)
            .style(normal_style)
            .block(Block::default().borders(Borders::ALL).title(help_title))
            .wrap(Wrap { trim: true });

        // Draw a background for the help box to create an overlay effect
        let background = Block::default()
            .style(Style::default().bg(Color::Black))
            .borders(Borders::NONE);

        frame.render_widget(Clear, help_area); // Clear the area first
        frame.render_widget(background, help_area);
        frame.render_widget(help, help_area);

        Ok(())
    }

    // Implement as_any and as_any_mut methods
    crate::impl_component_as_any!(HelpView);
}
