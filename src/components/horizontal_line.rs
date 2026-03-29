use std::hash::Hash;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::Frame;

use crate::components::border::{
    BorderPreset, BorderPropagation, BorderStyle, BorderType, ControlChrome,
};
use crate::themes::{Theme, THEME_NORMAL};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeConstraint, ThemeBinding, Themed, UiRawEvent,
};

#[derive(Clone, Debug)]
pub struct HorizontalLine<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    title: Option<String>,
    line_char: char,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    theme_binding: ThemeBinding,
}

impl<Id: Clone + Eq + Hash + 'static> HorizontalLine<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            title: None,
            line_char: '\u{2500}',
            chrome: ControlChrome::from_style(BorderStyle::from_preset(BorderPreset::None))
                .with_theme_prefix("system.line.border"),
            size_constraint: SizeConstraint::default(),
            theme_binding: ThemeBinding::default(),
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn with_line_char(mut self, line_char: char) -> Self {
        self.line_char = line_char;
        self
    }

    pub fn with_border_type(
        mut self,
        border_type: BorderType,
        propagation: BorderPropagation,
    ) -> Self {
        if !matches!(propagation, BorderPropagation::OnlyInherited) {
            self.chrome.set_border_type(border_type);
        }
        self
    }

    pub fn with_width(mut self, width: u16) -> Self {
        self.size_constraint = self.size_constraint.with_width(width);
        self
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme);
        self
    }

    fn draw_line(&self, buf: &mut Buffer, area: Rect, theme: &Theme) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let line_style = Style::default().fg(Color::White).bg(normal.bg);
        let text_style = Style::default().fg(normal.fg).bg(normal.bg);

        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(" ");
                cell.set_style(text_style);
            }
        }

        let mut x = area.x;
        if let Some(title) = &self.title {
            let available = area.width as usize;
            if available == 0 {
                return;
            }
            buf.set_stringn(x, area.y, title, available, text_style);
            let consumed = title.chars().count().min(available) as u16;
            x = x.saturating_add(consumed);
            if x < area.x.saturating_add(area.width) {
                if let Some(cell) = buf.cell_mut((x, area.y)) {
                    cell.set_symbol(" ");
                    cell.set_style(text_style);
                }
                x = x.saturating_add(1);
            }
        }

        let line = self.line_char.to_string();
        while x < area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(&line);
                cell.set_style(line_style);
            }
            x = x.saturating_add(1);
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for HorizontalLine<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for HorizontalLine<Id> {
    fn set_focused(&mut self, _focused: bool) {}

    fn can_focus(&self) -> bool {
        false
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for HorizontalLine<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.theme_binding.set_merged_theme(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> HandleEvent for HorizontalLine<Id> {
    fn handle_event(
        &mut self,
        _area: Rect,
        _event: UiRawEvent,
        _bus: &mut crate::system::EventBus,
    ) -> EventResult {
        EventResult::Bubble
    }

    fn handle_hotkey(
        &mut self,
        _key: crossterm::event::KeyEvent,
        _bus: &mut crate::system::EventBus,
    ) -> EventResult {
        EventResult::Bubble
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for HorizontalLine<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let theme = self.theme_binding.resolve(&ctx.theme);
        let border = self.chrome.resolved_visual(&theme, false, false);
        let Some(inner) = border.render(frame, area) else {
            return;
        };
        self.draw_line(frame.buffer_mut(), Rect::new(inner.x, inner.y, inner.width, 1), &theme);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for HorizontalLine<Id> {
fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
        let mut size = ComponentSize::new(
            self.title
                .as_ref()
                .map(|title| title.chars().count() as u16 + 2)
                .unwrap_or(1),
            1,
        );
        if self.chrome.visual().has_border() {
            size.width = size.width.saturating_add(2);
            size.height = size.height.saturating_add(2);
        }
        self.size_constraint.apply_to(size)
    
        })
    }}

