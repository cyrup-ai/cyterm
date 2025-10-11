use super::Component;
use crate::{action::Action, config::Config, ui::theme::DraculaTheme};
use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};

pub struct StatusBar {
    config: Config,
}

impl Default for StatusBar {
    fn default() -> Self {
        Self {
            config: Config::default(),
        }
    }
}

impl StatusBar {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Component for StatusBar {
    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        let status = Paragraph::new("CyTerm v0.1.0 | Press Ctrl+Q to quit")
            .style(
                Style::default()
                    .bg(DraculaTheme::CURRENT_LINE)
                    .fg(DraculaTheme::FOREGROUND),
            )
            .alignment(Alignment::Center);
        frame.render_widget(status, area);
        Ok(())
    }

    crate::impl_component_as_any!(StatusBar);
}
