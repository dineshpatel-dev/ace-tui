use ratatui::layout::Rect;

pub fn splitter_hit_vertical(column: u16, row: u16, x: u16, area: Rect) -> bool {
    if area.width == 0 || area.height == 0 {
        return false;
    }
    column == x
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

pub fn splitter_hit_horizontal(column: u16, row: u16, y: u16, area: Rect) -> bool {
    if area.width == 0 || area.height == 0 {
        return false;
    }
    row == y
        && column >= area.x
        && column < area.x.saturating_add(area.width)
}
