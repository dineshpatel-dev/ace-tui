use std::hash::Hash;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use crate::components::border::{
    BorderPreset, BorderPropagation, BorderStyle, BorderType, ControlChrome,
};
use crate::themes::{THEME_NORMAL, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeConstraint, ThemeBinding, Themed, UiRawEvent,
};

#[derive(Clone, Debug)]
pub struct VerticalLine<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    line_char: char,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    theme_binding: ThemeBinding,
}

impl<Id: Clone + Eq + Hash + 'static> VerticalLine<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            line_char: '\u{2502}',
            chrome: ControlChrome::from_style(BorderStyle::from_preset(BorderPreset::None))
                .with_theme_prefix("system.line.border"),
            size_constraint: SizeConstraint::default(),
            theme_binding: ThemeBinding::default(),
        }
    }

    pub fn with_line_char(mut self, line_char: char) -> Self {
        self.line_char = line_char;
        self
    }

    pub fn with_no_border(self) -> Self {
        self.with_border_type(BorderType::None, BorderPropagation::Local)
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

    pub fn with_height(mut self, height: u16) -> Self {
        self.size_constraint = self.size_constraint.with_height(height);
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
        let line = self.line_char.to_string();

        for y in area.y..area.y.saturating_add(area.height) {
            if let Some(cell) = buf.cell_mut((area.x, y)) {
                cell.set_symbol(&line);
                cell.set_style(line_style);
            }
            for x in area.x.saturating_add(1)..area.x.saturating_add(area.width) {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_symbol(" ");
                    cell.set_style(text_style);
                }
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for VerticalLine<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for VerticalLine<Id> {
    fn set_focused(&mut self, _focused: bool) {}

    fn can_focus(&self) -> bool {
        false
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for VerticalLine<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.theme_binding.set_merged_theme(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> HandleEvent for VerticalLine<Id> {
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

impl<Id: Clone + Eq + Hash + 'static> Render for VerticalLine<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let theme = self.theme_binding.resolve(&ctx.theme);
        let border = self.chrome.resolved_visual(&theme, false, false);
        let Some(inner) = border.render(frame, area) else {
            return;
        };
        self.draw_line(
            frame.buffer_mut(),
            Rect::new(inner.x, inner.y, 1, inner.height),
            &theme,
        );
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for VerticalLine<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            let border = self.chrome.visual();
            let size = ComponentSize::new(
                1u16.saturating_add(border.width_overhead()),
                1u16.saturating_add(border.height_overhead()),
            );
            self.size_constraint.apply_to(size)
        })
    }
}
