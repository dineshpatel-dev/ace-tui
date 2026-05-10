use std::hash::Hash;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::system::EventBus;
use crate::themes::{THEME_BORDER, THEME_NORMAL, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeHint, ThemeBinding, Themed, UiAction, UiRawEvent,
};

pub struct NavMenuItem {
    pub key: String,
    pub label: String,
}

impl NavMenuItem {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
        }
    }
}

pub struct NavMenu<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    title: Option<String>,
    items: Vec<NavMenuItem>,
    hovered: Option<usize>,
    selected: Option<usize>,
    focused: bool,
    theme_binding: ThemeBinding,
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> NavMenu<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            title: None,
            items: Vec::new(),
            hovered: None,
            selected: None,
            focused: false,
            theme_binding: ThemeBinding::default(),
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn with_item(mut self, key: impl Into<String>, label: impl Into<String>) -> Self {
        self.items.push(NavMenuItem::new(key, label));
        self
    }

    fn hit_test(&self, area: Rect, column: u16, row: u16) -> Option<usize> {
        if column < area.x || column >= area.x.saturating_add(area.width) {
            return None;
        }
        if row < area.y || row >= area.y.saturating_add(area.height) {
            return None;
        }
        let local = row - area.y;
        let header_rows = if self.title.is_some() { 2u16 } else { 0 };
        if local < header_rows {
            return None;
        }
        let item_index = (local - header_rows) as usize;
        if item_index < self.items.len() {
            Some(item_index)
        } else {
            None
        }
    }

    fn emit_selected(&self, index: usize, bus: &mut EventBus) {
        if let Some(item) = self.items.get(index) {
            let id: crate::system::Id = self.id.clone().into();
            bus.publish(UiAction::NavItemSelected {
                id,
                key: item.key.clone(),
                label: item.label.clone(),
            });
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> Identified<Id> for NavMenu<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> Render for NavMenu<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let normal_fgbg = ctx.theme.fgbg_or_default(THEME_NORMAL);
        let border_fgbg = ctx.theme.fgbg_or_default(THEME_BORDER);
        let normal_fg = normal_fgbg.fg;
        let dim_fg = border_fgbg.fg;
        let bg = normal_fgbg.bg;

        let hover_fg = Color::White;
        let hover_bg = Color::Rgb(40, 45, 65);
        let title_fg = normal_fg;

        let mut y = area.y;

        // Title row
        if let Some(title) = &self.title {
            if y < area.y + area.height {
                let title_line = Line::from(vec![Span::styled(
                    format!(" {:<width$}", title, width = area.width as usize - 1),
                    Style::default()
                        .fg(title_fg)
                        .bg(bg)
                        .add_modifier(Modifier::BOLD),
                )]);
                frame.render_widget(
                    Paragraph::new(title_line),
                    Rect::new(area.x, y, area.width, 1),
                );
                y += 1;
            }

            // Separator
            if y < area.y + area.height {
                let sep: String = "\u{2500}".repeat(area.width as usize);
                let sep_line = Line::from(Span::styled(sep, Style::default().fg(dim_fg).bg(bg)));
                frame.render_widget(
                    Paragraph::new(sep_line),
                    Rect::new(area.x, y, area.width, 1),
                );
                y += 1;
            }
        }

        // Items
        for (i, item) in self.items.iter().enumerate() {
            if y >= area.y + area.height {
                break;
            }

            let is_hovered = self.hovered == Some(i) || self.selected == Some(i);
            let (fg, item_bg, indicator) = if is_hovered {
                (hover_fg, hover_bg, "\u{25b6} ") // ▶
            } else {
                (dim_fg, bg, "  ")
            };

            let label = format!(
                "{}{:<width$}",
                indicator,
                item.label,
                width = area.width.saturating_sub(2) as usize,
            );
            let item_line = Line::from(Span::styled(label, Style::default().fg(fg).bg(item_bg)));
            frame.render_widget(
                Paragraph::new(item_line),
                Rect::new(area.x, y, area.width, 1),
            );
            y += 1;
        }

        // Fill remaining rows with background
        while y < area.y + area.height {
            let blank = " ".repeat(area.width as usize);
            let blank_line = Line::from(Span::styled(blank, Style::default().fg(dim_fg).bg(bg)));
            frame.render_widget(
                Paragraph::new(blank_line),
                Rect::new(area.x, y, area.width, 1),
            );
            y += 1;
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> Component for NavMenu<Id> {
    fn size_hint(&self) -> SizeHint {
        let header = if self.title.is_some() { 2u16 } else { 0u16 };
        let h = header + self.items.len() as u16;
        SizeHint {
            min: ComponentSize::new(10, h),
            preferred: ComponentSize::new(20, h),
            max: None,
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> Focusable for NavMenu<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.hovered = None;
        }
    }

    fn focus_first(&mut self) {
        self.focused = true;
        if !self.items.is_empty() {
            self.selected = Some(0);
        }
    }

    fn focus_last(&mut self) {
        self.focused = true;
        if !self.items.is_empty() {
            self.selected = Some(self.items.len() - 1);
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> HandleEvent for NavMenu<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        match event {
            UiRawEvent::MouseMove { column, row } => {
                let hit = self.hit_test(area, column, row);
                self.hovered = hit;
                if hit.is_some() {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                if let Some(index) = self.hit_test(area, column, row) {
                    self.selected = Some(index);
                    self.emit_selected(index, bus);
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MoveUp => {
                if let Some(sel) = self.selected {
                    self.selected = Some(sel.saturating_sub(1));
                } else if !self.items.is_empty() {
                    self.selected = Some(0);
                }
                EventResult::Handled
            }
            UiRawEvent::MoveDown => {
                if let Some(sel) = self.selected {
                    self.selected = Some((sel + 1).min(self.items.len().saturating_sub(1)));
                } else if !self.items.is_empty() {
                    self.selected = Some(0);
                }
                EventResult::Handled
            }
            UiRawEvent::Activate => {
                if let Some(index) = self.selected {
                    self.emit_selected(index, bus);
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            _ => EventResult::Bubble,
        }
    }

    fn handle_action(&mut self, _action: &UiAction) {}
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> Themed for NavMenu<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        self.theme_binding.set_merged_theme(theme);
    }
}
