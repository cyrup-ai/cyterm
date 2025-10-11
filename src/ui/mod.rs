pub mod pseudo_terminal;
pub mod theme;
pub mod throbber;
pub mod util;
pub mod widgets;

use crate::app::App;
pub use theme::DraculaTheme;

pub fn ui(f: &mut ratatui::Frame<'_>, app: &mut App) -> color_eyre::Result<()> {
    // Delegate to App's component-based rendering
    app.draw(f)
}
