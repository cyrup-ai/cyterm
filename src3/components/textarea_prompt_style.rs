use ratatui::style::Style;

/// TextareaPromptStyle defines styling methods for text area components.
pub trait TextareaPromptStyle {
    /// Get the current style
    fn get_style(&self) -> Style;

    /// Set a new style and return self for method chaining
    fn set_style(&mut self, style: Style) -> &mut Self;

    /// Reset style to default and return self for method chaining
    fn reset_style(&mut self) -> &mut Self;
}
