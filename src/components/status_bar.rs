use super::Component;
use crate::{app::types::Mode, config::Config};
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
            .style(self.config.get_style_or(
                Mode::Command,
                "status_bar_fg",
                Style::default().fg(Color::Black).bg(Color::Blue),
            ))
            .alignment(Alignment::Center);
        frame.render_widget(status, area);
        Ok(())
    }

    crate::impl_component_as_any!(StatusBar);
}
