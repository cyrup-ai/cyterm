use super::Component;
use crate::{action::Action, config::Config, types::Mode};
use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};

pub struct HelpView {
    config: Config,
    visible: bool,
}

impl Default for HelpView {
    fn default() -> Self {
        Self {
            config: Config::default(),
            visible: false,
        }
    }
}

impl HelpView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }
}

impl Component for HelpView {
    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        if matches!(action, Action::ToggleHelp) {
            self.toggle();
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        if !self.visible {
            return Ok(());
        }

        let help_text = vec![
            "Keyboard Shortcuts:",
            "",
            "Ctrl+Q         - Quit",
            "Enter          - Execute command",
            "Shift+Enter    - Insert newline",
            "Ctrl+Up/Down   - Scroll output",
            "Up/Down        - Command history / Navigate jobs",
            "Tab            - Toggle view/Tab completion",
            "Ctrl+H         - Toggle help",
            "",
            "Jobs View:",
            "x              - Cancel selected job",
            "X (Shift+x)    - Cancel all running jobs",
        ];

        let paragraph = Paragraph::new(help_text.join("\n"))
            .block(
                Block::default().borders(Borders::ALL).title("Help").style(
                    self.config
                        .get_style_or(Mode::Home, "normal", Style::default()),
                ),
            )
            .style(self.config.get_style_or(
                Mode::Home,
                "normal",
                Style::default().fg(Color::White),
            ));

        // Center the help view
        let popup_area = centered_rect(60, 60, area);
        frame.render_widget(Clear, popup_area);
        frame.render_widget(paragraph, popup_area);

        Ok(())
    }

    crate::impl_component_as_any!(HelpView);
}

/// Helper function to create a centered rect
fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
