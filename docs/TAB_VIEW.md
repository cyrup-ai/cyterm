# Tab View

## Overview

The Tab View component manages multiple tabbed content areas in the UI, allowing users to switch between different views or sessions.

## API Reference

```rust
pub struct TabView<T> {
    // Tabs with their content
    tabs: Vec<(String, T)>,
    // Currently selected tab
    selected: usize,
    // Tab style
    style: TabStyle,
}

pub struct TabStyle {
    // Normal tab style
    normal: Style,
    // Selected tab style
    selected: Style,
    // Tab border style
    border: Style,
}

impl<T> TabView<T> {
    // Create a new tab view
    pub fn new() -> Self;
    
    // Add a new tab
    pub fn add_tab(&mut self, title: String, content: T);
    
    // Remove a tab
    pub fn remove_tab(&mut self, index: usize) -> Option<T>;
    
    // Select a tab
    pub fn select(&mut self, index: usize);
    
    // Get currently selected tab content
    pub fn current(&self) -> Option<&T>;
    
    // Get mutable reference to current tab content
    pub fn current_mut(&mut self) -> Option<&mut T>;
    
    // Get number of tabs
    pub fn len(&self) -> usize;
    
    // Check if there are no tabs
    pub fn is_empty(&self) -> bool;
    
    // Set style for tabs
    pub fn set_style(&mut self, style: TabStyle);
}

impl<T> Widget for TabView<T>
where
    T: Widget,
{
    fn render(self, area: Rect, buf: &mut Buffer);
}
```

## Implementation Details

The Tab View component uses ratatui widgets to render tabs and their content:

```rust
impl<T> Widget for TabView<T>
where
    T: Widget,
{
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Create tab area at the top
        let tabs_height = 1;
        let tab_area = Rect::new(area.x, area.y, area.width, tabs_height);
        let content_area = Rect::new(
            area.x,
            area.y + tabs_height,
            area.width,
            area.height.saturating_sub(tabs_height),
        );
        
        // Create tab titles
        let titles: Vec<Span> = self.tabs
            .iter()
            .enumerate()
            .map(|(i, (title, _))| {
                let style = if i == self.selected {
                    self.style.selected
                } else {
                    self.style.normal
                };
                Span::styled(title, style)
            })
            .collect();
        
        // Create tabs widget
        let tabs = Tabs::new(titles)
            .block(Block::default().borders(Borders::TOP).style(self.style.border))
            .highlight_style(self.style.selected)
            .select(self.selected);
        
        // Render tabs
        tabs.render(tab_area, buf);
        
        // Render selected tab content
        if let Some((_, content)) = self.tabs.get(self.selected) {
            content.clone().render(content_area, buf);
        }
    }
}
```

## Usage Example

```rust
// Create tab view
let mut tab_view = TabView::new();

// Add tabs
tab_view.add_tab("Tab 1".to_string(), Paragraph::new("Content for Tab 1"));
tab_view.add_tab("Tab 2".to_string(), Paragraph::new("Content for Tab 2"));
tab_view.add_tab("Tab 3".to_string(), Paragraph::new("Content for Tab 3"));

// Set custom style
tab_view.set_style(TabStyle {
    normal: Style::default().fg(Color::Gray),
    selected: Style::default().fg(Color::Blue).add_modifier(Modifier::BOLD),
    border: Style::default().fg(Color::White),
});

// Render tab view
f.render_widget(tab_view, area);

// Handle tab selection
if let Event::Key(KeyEvent { code: KeyCode::Tab, .. }) = event {
    // Select next tab
    let next_index = (tab_view.selected + 1) % tab_view.len();
    tab_view.select(next_index);
}
```

## Integration Points

The Tab View component integrates with:

1. **Application State**: Stores the active tab and tab content
2. **UI Rendering**: Renders tab bars and content
3. **Event Handling**: Processes tab selection events
4. **Content Components**: Displays content components within tabs

## Customization

The Tab View can be customized in several ways:

1. **Tab Styles**: Custom styles for normal, selected, and border elements
2. **Tab Positioning**: Tabs can be positioned at the top, bottom, left, or right
3. **Content Types**: Any widget can be used as tab content
4. **Tab Operations**: Tabs can be added, removed, and reordered dynamically
