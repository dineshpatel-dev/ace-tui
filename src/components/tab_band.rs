use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::Frame;

use crate::system::{EventBus, Id as CoreId};
use crate::themes::{Theme, THEME_BORDER, THEME_BORDER_FOCUS, THEME_NORMAL, THEME_PRIMARY,
    THEME_PANE_TITLEBAR, THEME_PANE_TITLEBAR_FOCUS,
    THEME_PANE_TITLEBAR_FOCUS_GRADIENT_START, THEME_PANE_TITLEBAR_FOCUS_GRADIENT_END,
    THEME_PANE_TITLEBAR_GRADIENT_START, THEME_PANE_TITLEBAR_GRADIENT_END};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeHint, ThemeBinding, Themed, UiAction, UiRawEvent, gradient_color_at,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TabBandStyle {
    #[default]
    Line,
    Flat,
    /// Active tab leaves an open gap in the separator line with ┘/└ corners.
    Raised,
}

#[derive(Clone, Debug)]
pub struct TabEntry {
    pub id: CoreId,
    pub name: String,
    pub closable: bool,
}

impl TabEntry {
    fn label_width(&self) -> u16 {
        let base = self.name.chars().count() as u16 + 2;
        if self.closable { base + 2 } else { base }
    }
}

pub struct TabBand {
    pub id: CoreId,
    pub tabs: Vec<TabEntry>,
    pub active_index: usize,
    pub scroll_offset: usize,
    pub style: TabBandStyle,
    pub show_separator: bool,
    pub focused: bool,
    /// Set by the parent TabbedPane to propagate outer-pane focus for colour purposes.
    pub outer_focused: bool,
    hovered_index: Option<usize>,
    hovered_close: Option<usize>,
    hovered_right: bool,
    hovered_left: bool,
    theme_binding: ThemeBinding,
}

impl TabBand {
    pub fn new(id: CoreId) -> Self {
        Self {
            id,
            tabs: Vec::new(),
            active_index: 0,
            scroll_offset: 0,
            style: TabBandStyle::default(),
            show_separator: true,
            focused: false,
            outer_focused: false,
            hovered_index: None,
            hovered_close: None,
            hovered_right: false,
            hovered_left: false,
            theme_binding: ThemeBinding::default(),
        }
    }

    pub fn with_style(mut self, style: TabBandStyle) -> Self {
        self.style = style;
        self
    }

    pub fn with_separator(mut self, show: bool) -> Self {
        self.show_separator = show;
        self
    }

    pub fn add_tab(&mut self, id: CoreId, name: impl Into<String>, closable: bool) {
        self.tabs.push(TabEntry { id, name: name.into(), closable });
    }

    pub fn remove_tab(&mut self, id: &CoreId) {
        let Some(pos) = self.tabs.iter().position(|t| &t.id == id) else { return };
        self.tabs.remove(pos);
        if self.active_index >= self.tabs.len() && !self.tabs.is_empty() {
            self.active_index = self.tabs.len() - 1;
        }
        if self.scroll_offset > 0 && self.scroll_offset >= self.tabs.len() {
            self.scroll_offset = self.tabs.len().saturating_sub(1);
        }
    }

    pub fn set_active_by_id(&mut self, id: &CoreId) {
        if let Some(pos) = self.tabs.iter().position(|t| &t.id == id) {
            self.active_index = pos;
            self.ensure_active_visible(80);
        }
    }

    pub fn active_tab_id(&self) -> Option<&CoreId> {
        self.tabs.get(self.active_index).map(|t| &t.id)
    }

    pub fn band_height(&self) -> u16 {
        1 + if self.show_separator { 1 } else { 0 }
    }

    fn ensure_active_visible(&mut self, width: u16) {
        if self.active_index < self.scroll_offset {
            self.scroll_offset = self.active_index;
            return;
        }
        let left_arrow_w: u16 = if self.scroll_offset > 0 { 2 } else { 0 };
        let right_arrow_w: u16 = 2;
        let usable = width.saturating_sub(left_arrow_w + right_arrow_w);
        let mut used = 0u16;
        for (i, tab) in self.tabs.iter().enumerate().skip(self.scroll_offset) {
            if i == self.active_index {
                return;
            }
            used = used.saturating_add(tab.label_width());
            if used >= usable {
                self.scroll_offset += 1;
                self.ensure_active_visible(width);
                return;
            }
        }
    }

    fn compute_layout(&self, area: Rect) -> TabLayout {
        let show_left = self.scroll_offset > 0;
        let mut x = area.x;
        if show_left {
            x += 2;
        }
        let right_reserve: u16 = 2;
        let max_x = area.x.saturating_add(area.width).saturating_sub(right_reserve);

        let mut items: Vec<TabLayoutItem> = Vec::new();
        let mut show_right = false;

        for (i, tab) in self.tabs.iter().enumerate().skip(self.scroll_offset) {
            let w = tab.label_width();
            if x.saturating_add(w) > max_x {
                show_right = true;
                break;
            }
            let close_x = if tab.closable {
                Some(x + tab.name.chars().count() as u16 + 2)
            } else {
                None
            };
            items.push(TabLayoutItem {
                tab_index: i,
                x_start: x,
                x_end: x.saturating_add(w),
                close_x,
            });
            x = x.saturating_add(w);
        }

        TabLayout {
            items,
            show_left,
            show_right,
            left_x: area.x,
            right_x: area.x.saturating_add(area.width).saturating_sub(2),
        }
    }
}

#[derive(Debug)]
struct TabLayoutItem {
    tab_index: usize,
    x_start: u16,
    x_end: u16,
    close_x: Option<u16>,
}

#[derive(Debug)]
struct TabLayout {
    items: Vec<TabLayoutItem>,
    show_left: bool,
    show_right: bool,
    left_x: u16,
    right_x: u16,
}

impl TabBand {
    fn border_fg(&self, theme: &Theme) -> ratatui::style::Color {
        if self.focused || self.outer_focused {
            theme.fgbg_or_default(THEME_BORDER_FOCUS).fg
        } else {
            theme.fgbg_or_default(THEME_BORDER).fg
        }
    }
}

impl Identified<CoreId> for TabBand {
    fn id(&self) -> &CoreId {
        &self.id
    }
}

impl Themed for TabBand {
    fn apply_theme(&mut self, theme: Theme) {
        self.theme_binding.set_merged_theme(theme);
    }
}

impl Focusable for TabBand {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
    fn can_focus(&self) -> bool {
        !self.tabs.is_empty()
    }
}

impl Component for TabBand {
    fn size_hint(&self) -> SizeHint {
        let h = self.band_height();
        let w: u16 = self.tabs.iter().map(|t| t.label_width()).sum::<u16>() + 4;
        let size = ComponentSize::new(w.max(10), h);
        SizeHint { min: size, preferred: size, max: None }
    }
}

impl Render for TabBand {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme_binding.resolve(&ctx.theme);
        let tab_row_area = Rect::new(area.x, area.y, area.width, 1);
        let layout = self.compute_layout(tab_row_area);

        match self.style {
            TabBandStyle::Line => self.render_line_style(frame, tab_row_area, &layout, &theme),
            TabBandStyle::Flat => self.render_flat_style(frame, tab_row_area, &layout, &theme),
            TabBandStyle::Raised => self.render_raised_tabs(frame, tab_row_area, &layout, &theme),
        }

        if self.show_separator && area.height >= 2 {
            let sep_area = Rect::new(area.x, area.y + 1, area.width, 1);
            match self.style {
                TabBandStyle::Raised => {
                    self.render_open_separator(frame, sep_area, &layout, &theme)
                }
                _ => self.render_separator(frame, sep_area, &theme),
            }
        }
    }
}

impl TabBand {
    fn render_line_style(&self, frame: &mut Frame<'_>, area: Rect, layout: &TabLayout, theme: &Theme) {
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let primary = theme.fgbg_or_default(THEME_PRIMARY);
        let border_fg = self.border_fg(theme);

        let bg_style = Style::default().fg(normal.fg).bg(normal.bg);
        let inactive_style = Style::default().fg(Color::DarkGray).bg(normal.bg);
        let active_style = Style::default().fg(primary.fg).bg(primary.bg).add_modifier(Modifier::BOLD);
        let close_style = Style::default().fg(Color::DarkGray).bg(normal.bg);
        let close_hover_style = Style::default().fg(Color::LightRed).bg(normal.bg);
        let arrow_style = Style::default().fg(border_fg).bg(normal.bg);
        let arrow_dim_style = Style::default().fg(Color::DarkGray).bg(normal.bg);

        let buf = frame.buffer_mut();
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(" ");
                cell.set_style(bg_style);
            }
        }

        if layout.show_left {
            let sty = if self.hovered_left { arrow_style } else { arrow_dim_style };
            buf.set_string(layout.left_x, area.y, "\u{2039} ", sty);
        }

        if layout.show_right {
            let sty = if self.hovered_right { arrow_style } else { arrow_dim_style };
            buf.set_string(layout.right_x, area.y, " \u{203A}", sty);
        }

        for item in &layout.items {
            let tab = &self.tabs[item.tab_index];
            let is_active = item.tab_index == self.active_index;
            let is_hovered = self.hovered_index == Some(item.tab_index);

            let tab_style = if is_active {
                active_style
            } else if is_hovered {
                Style::default().fg(normal.fg).bg(normal.bg).add_modifier(Modifier::UNDERLINED)
            } else {
                inactive_style
            };

            let label = format!(" {}", tab.name);
            buf.set_string(item.x_start, area.y, &label, tab_style);

            if let Some(cx) = item.close_x {
                let c_sty = if self.hovered_close == Some(item.tab_index) {
                    close_hover_style
                } else {
                    close_style
                };
                buf.set_string(item.x_start + label.chars().count() as u16, area.y, " ", tab_style);
                buf.set_string(cx, area.y, "\u{00D7}", c_sty);
            } else {
                buf.set_string(item.x_start + label.chars().count() as u16, area.y, " ", tab_style);
            }
        }
    }

    fn render_flat_style(&self, frame: &mut Frame<'_>, area: Rect, layout: &TabLayout, theme: &Theme) {
        let titlebar = if self.focused {
            theme.fgbg_or_default(THEME_PANE_TITLEBAR_FOCUS)
        } else {
            theme.fgbg_or_default(THEME_PANE_TITLEBAR)
        };

        let (grad_start, grad_end) = if self.focused {
            (
                theme.resolve_color(THEME_PANE_TITLEBAR_FOCUS_GRADIENT_START).unwrap_or(titlebar.bg),
                theme.resolve_color(THEME_PANE_TITLEBAR_FOCUS_GRADIENT_END).unwrap_or(titlebar.bg),
            )
        } else {
            (
                theme.resolve_color(THEME_PANE_TITLEBAR_GRADIENT_START).unwrap_or(titlebar.bg),
                theme.resolve_color(THEME_PANE_TITLEBAR_GRADIENT_END).unwrap_or(titlebar.bg),
            )
        };

        let active_tab_bg = if self.focused {
            theme.fgbg_or_default(THEME_PANE_TITLEBAR_FOCUS).bg
        } else {
            theme.fgbg_or_default(THEME_PANE_TITLEBAR).bg
        };

        let buf = frame.buffer_mut();

        for (offset, x) in (area.x..area.x.saturating_add(area.width)).enumerate() {
            let bg = gradient_color_at(grad_start, grad_end, offset as u16, area.width);
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(" ");
                cell.set_style(Style::default().fg(titlebar.fg).bg(bg));
            }
        }

        let close_hover_style = Style::default().fg(Color::LightRed).bg(active_tab_bg);

        if layout.show_left {
            let offset = (layout.left_x - area.x) as u16;
            let bg = gradient_color_at(grad_start, grad_end, offset, area.width);
            let sty = if self.hovered_left {
                Style::default().fg(Color::White).bg(bg)
            } else {
                Style::default().fg(Color::DarkGray).bg(bg)
            };
            buf.set_string(layout.left_x, area.y, "\u{2039} ", sty);
        }

        if layout.show_right {
            let offset = (layout.right_x - area.x) as u16;
            let bg = gradient_color_at(grad_start, grad_end, offset, area.width);
            let sty = if self.hovered_right {
                Style::default().fg(Color::White).bg(bg)
            } else {
                Style::default().fg(Color::DarkGray).bg(bg)
            };
            buf.set_string(layout.right_x, area.y, " \u{203A}", sty);
        }

        for item in &layout.items {
            let tab = &self.tabs[item.tab_index];
            let is_active = item.tab_index == self.active_index;

            let tab_bg = if is_active { active_tab_bg } else {
                gradient_color_at(grad_start, grad_end, (item.x_start - area.x) as u16, area.width)
            };
            let tab_fg = if is_active { Color::White } else { Color::Rgb(200, 200, 200) };
            let tab_style = if is_active {
                Style::default().fg(tab_fg).bg(tab_bg).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(tab_fg).bg(tab_bg)
            };

            let label = format!(" {}", tab.name);
            buf.set_string(item.x_start, area.y, &label, tab_style);

            if let Some(cx) = item.close_x {
                let c_sty = if self.hovered_close == Some(item.tab_index) {
                    close_hover_style
                } else {
                    Style::default().fg(Color::Rgb(160, 160, 160)).bg(tab_bg)
                };
                buf.set_string(item.x_start + label.chars().count() as u16, area.y, " ", tab_style);
                buf.set_string(cx, area.y, "\u{00D7}", c_sty);
            } else {
                buf.set_string(item.x_start + label.chars().count() as u16, area.y, " ", tab_style);
            }
        }
    }

    fn render_raised_tabs(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        layout: &TabLayout,
        theme: &Theme,
    ) {
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let border_fg = self.border_fg(theme);

        let bg_style = Style::default().fg(normal.fg).bg(normal.bg);
        let active_style = Style::default()
            .fg(Color::White)
            .bg(normal.bg)
            .add_modifier(Modifier::BOLD);
        let inactive_style = Style::default().fg(Color::DarkGray).bg(normal.bg);
        let close_style = Style::default().fg(Color::DarkGray).bg(normal.bg);
        let close_hover_style = Style::default().fg(Color::LightRed).bg(normal.bg);
        let divider_style = Style::default().fg(border_fg).bg(normal.bg);
        let arrow_style = Style::default().fg(border_fg).bg(normal.bg);
        let arrow_dim_style = Style::default().fg(Color::DarkGray).bg(normal.bg);

        let buf = frame.buffer_mut();
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(" ");
                cell.set_style(bg_style);
            }
        }

        if layout.show_left {
            let sty = if self.hovered_left { arrow_style } else { arrow_dim_style };
            buf.set_string(layout.left_x, area.y, "\u{2039} ", sty);
        }
        if layout.show_right {
            let sty = if self.hovered_right { arrow_style } else { arrow_dim_style };
            buf.set_string(layout.right_x, area.y, " \u{203A}", sty);
        }

        for (slot, item) in layout.items.iter().enumerate() {
            let tab = &self.tabs[item.tab_index];
            let is_active = item.tab_index == self.active_index;
            let is_hovered = self.hovered_index == Some(item.tab_index);

            // Draw divider before each tab except the first visible one
            if slot > 0 {
                let div_x = item.x_start;
                buf.set_string(div_x, area.y, "\u{2502}", divider_style); // │
            }
            let text_x = if slot > 0 { item.x_start + 1 } else { item.x_start };

            let tab_style = if is_active {
                active_style
            } else if is_hovered {
                Style::default().fg(Color::White).bg(normal.bg)
            } else {
                inactive_style
            };

            let label = format!(" {}", tab.name);
            buf.set_string(text_x, area.y, &label, tab_style);

            if let Some(cx) = item.close_x {
                let cx_adj = if slot > 0 { cx + 1 } else { cx };
                let c_sty = if self.hovered_close == Some(item.tab_index) {
                    close_hover_style
                } else {
                    close_style
                };
                buf.set_string(
                    text_x + label.chars().count() as u16,
                    area.y,
                    " ",
                    tab_style,
                );
                buf.set_string(cx_adj, area.y, "\u{00D7}", c_sty);
            } else {
                buf.set_string(
                    text_x + label.chars().count() as u16,
                    area.y,
                    " ",
                    tab_style,
                );
            }
        }
    }

    fn render_open_separator(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        layout: &TabLayout,
        theme: &Theme,
    ) {
        let border_fg = self.border_fg(theme);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let line_style = Style::default().fg(border_fg);
        let gap_style = Style::default().fg(normal.fg).bg(normal.bg);

        let active_item = layout
            .items
            .iter()
            .enumerate()
            .find(|(_, item)| item.tab_index == self.active_index);

        let buf = frame.buffer_mut();

        // For divider-aware layout: slot 0 has no leading divider, slots 1+ have a leading │.
        // The "open" gap in the separator covers x_start..x_end adjusted for the divider offset.
        // For slot > 0 the tab text starts one column to the right of x_start (divider lives at
        // x_start). The gap covers only the text columns; the divider column becomes ┘.
        let (gap_start, gap_end) = match active_item {
            Some((slot, item)) => {
                let gs = if slot > 0 { item.x_start + 1 } else { item.x_start };
                (gs, item.x_end)
            }
            None => (area.x + area.width, area.x + area.width),
        };

        for x in area.x..area.x.saturating_add(area.width) {
            if gap_start > area.x && x + 1 == gap_start {
                // ┘ corner just before the gap
                buf.set_string(x, area.y, "\u{2518}", line_style);
            } else if x >= gap_start && x < gap_end {
                // open gap under active tab
                buf.set_string(x, area.y, " ", gap_style);
            } else if x == gap_end {
                // └ corner just after the gap
                buf.set_string(x, area.y, "\u{2514}", line_style);
            } else {
                buf.set_string(x, area.y, "\u{2500}", line_style);
            }
        }
    }

    fn render_separator(&self, frame: &mut Frame<'_>, area: Rect, theme: &Theme) {
        let border_style = Style::default().fg(self.border_fg(theme));
        let buf = frame.buffer_mut();
        for x in area.x..area.x.saturating_add(area.width) {
            buf.set_string(x, area.y, "\u{2500}", border_style);
        }
    }
}

impl HandleEvent for TabBand {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        if area.width == 0 || area.height == 0 {
            return EventResult::Bubble;
        }
        let tab_row = Rect::new(area.x, area.y, area.width, 1);
        let layout = self.compute_layout(tab_row);

        match event {
            UiRawEvent::MouseMove { column, row } => {
                if row != area.y {
                    self.hovered_index = None;
                    self.hovered_close = None;
                    self.hovered_left = false;
                    self.hovered_right = false;
                    return EventResult::Bubble;
                }
                self.hovered_left = layout.show_left && column < layout.left_x + 2;
                self.hovered_right = layout.show_right && column >= layout.right_x;
                self.hovered_close = None;
                self.hovered_index = None;
                for item in &layout.items {
                    if column >= item.x_start && column < item.x_end {
                        self.hovered_index = Some(item.tab_index);
                        if let Some(cx) = item.close_x {
                            if column == cx {
                                self.hovered_close = Some(item.tab_index);
                                self.hovered_index = None;
                            }
                        }
                        break;
                    }
                }
                EventResult::Handled
            }
            UiRawEvent::MouseDown { column, row } if row == area.y => {
                if layout.show_left && column < layout.left_x + 2 {
                    if self.scroll_offset > 0 {
                        self.scroll_offset -= 1;
                    }
                    return EventResult::Handled;
                }
                if layout.show_right && column >= layout.right_x {
                    self.scroll_offset += 1;
                    return EventResult::Handled;
                }
                for item in &layout.items {
                    if column >= item.x_start && column < item.x_end {
                        if let Some(cx) = item.close_x {
                            if column == cx {
                                bus.publish(UiAction::TabCloseRequested {
                                    id: self.id.clone(),
                                    tab_id: self.tabs[item.tab_index].id.clone(),
                                });
                                return EventResult::Handled;
                            }
                        }
                        let tab_id = self.tabs[item.tab_index].id.clone();
                        self.active_index = item.tab_index;
                        bus.publish(UiAction::TabSelected {
                            id: self.id.clone(),
                            tab_id,
                        });
                        return EventResult::Handled;
                    }
                }
                EventResult::Bubble
            }
            UiRawEvent::KeyPress(key) if self.focused => {
                use crossterm::event::KeyCode;
                match key.code {
                    KeyCode::Left if self.active_index > 0 => {
                        self.active_index -= 1;
                        self.ensure_active_visible(area.width);
                        let tab_id = self.tabs[self.active_index].id.clone();
                        bus.publish(UiAction::TabSelected {
                            id: self.id.clone(),
                            tab_id,
                        });
                        EventResult::Handled
                    }
                    KeyCode::Right if self.active_index + 1 < self.tabs.len() => {
                        self.active_index += 1;
                        self.ensure_active_visible(area.width);
                        let tab_id = self.tabs[self.active_index].id.clone();
                        bus.publish(UiAction::TabSelected {
                            id: self.id.clone(),
                            tab_id,
                        });
                        EventResult::Handled
                    }
                    _ => EventResult::Bubble,
                }
            }
            _ => EventResult::Bubble,
        }
    }
}
