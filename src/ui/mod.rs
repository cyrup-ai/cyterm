pub mod pseudo_terminal;
pub mod theme;
pub mod throbber;
pub mod util;

use crate::app::App;

pub fn ui(f: &mut ratatui::Frame<'_>, app: &mut App) -> color_eyre::Result<()> {
    // Delegate to App's component-based rendering
    app.draw(f)
}
