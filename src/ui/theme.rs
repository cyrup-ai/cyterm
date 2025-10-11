//! DEPRECATED: DraculaTheme is no longer used in the application.
//! All colors are now config-driven via .config/config.json5
//!
//! This module is kept only for reference and will be removed in a future version.
//! Do not use DraculaTheme in new code.

#![allow(dead_code)]

use ratatui::style::Color;

/// Dracula color palette
#[deprecated(
    since = "0.2.0",
    note = "Use config-driven styles via Config::get_style_or()"
)]
pub struct DraculaTheme;

impl DraculaTheme {
    // Base colors
    pub const BACKGROUND: Color = Color::Rgb(39, 42, 54); // Dracula background
    pub const CURRENT_LINE: Color = Color::Rgb(68, 71, 90);
    pub const FOREGROUND: Color = Color::Rgb(248, 248, 242);
    pub const COMMENT: Color = Color::Rgb(98, 114, 164);
    pub const CYAN: Color = Color::Rgb(139, 233, 253);
    pub const GREEN: Color = Color::Rgb(80, 250, 123);
    #[allow(dead_code)]
    pub const ORANGE: Color = Color::Rgb(255, 184, 108);
    pub const PINK: Color = Color::Rgb(255, 121, 198);
    pub const RED: Color = Color::Rgb(255, 85, 85);
    pub const YELLOW: Color = Color::Rgb(241, 250, 140);
}
