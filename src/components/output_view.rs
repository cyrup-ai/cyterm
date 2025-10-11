use super::Component;
use crate::{action::Action, config::Config};
use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};

pub struct OutputView {
    config: Config,
}

impl Default for OutputView {
    fn default() -> Self {
        Self {
            config: Config::default(),
        }
    }
}

impl OutputView {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Component for OutputView {
    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn draw(&mut self, _frame: &mut Frame, _area: Rect) -> Result<()> {
        // Placeholder - not used in current src/ architecture
        Ok(())
    }

    crate::impl_component_as_any!(OutputView);
}
