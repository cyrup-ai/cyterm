use super::Component;
use crate::{action::Action, config::Config};
use color_eyre::Result;
use ratatui::{prelude::*, widgets::*};
use std::time::Instant;

pub struct FpsCounter {
    config: Config,
    last_frame: Instant,
    fps: f64,
    visible: bool,
}

impl Default for FpsCounter {
    fn default() -> Self {
        Self {
            config: Config::default(),
            last_frame: Instant::now(),
            fps: 0.0,
            visible: false,
        }
    }
}

impl FpsCounter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn toggle(&mut self) {
        self.visible = !self.visible;
    }
}

impl Component for FpsCounter {
    fn register_config_handler(&mut self, config: Config) -> Result<()> {
        self.config = config;
        Ok(())
    }

    fn update(&mut self, action: Action) -> Result<Option<Action>> {
        match action {
            Action::Render => {
                let now = Instant::now();
                let elapsed = now.duration_since(self.last_frame).as_secs_f64();
                if elapsed > 0.0 {
                    self.fps = 1.0 / elapsed;
                }
                self.last_frame = now;
            }
            Action::ToggleFps => {
                self.toggle();
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame, area: Rect) -> Result<()> {
        if !self.visible {
            return Ok(());
        }

        let fps_text = format!("FPS: {:.1}", self.fps);
        let paragraph = Paragraph::new(fps_text)
            .style(Style::default().fg(Color::Gray))
            .alignment(Alignment::Right);
        frame.render_widget(paragraph, area);
        Ok(())
    }

    crate::impl_component_as_any!(FpsCounter);
}
