use ratatui::{prelude::*, widgets::*};

use crate::{
    config::Config,
    types::{HistoryEntry, Mode},
    ui::{
        pseudo_terminal::{Cursor, PseudoTerminal},
        throbber::Throbber,
        util::rounded_border_set,
    },
};

/// Status indicator styles
pub struct StatusStyles {
    pub running: Style,
    pub completed: Style,
    pub failed: Style,
    pub cancelled: Style,
}

/// Rendering utilities for the unified view
pub struct Renderer;

impl Renderer {
    /// Extract status styles from config for job status indicators
