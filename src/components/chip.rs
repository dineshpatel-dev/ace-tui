use std::hash::Hash;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Style};
use ratatui::widgets::{Paragraph, Widget};

use crate::components::border::{BorderStyle, BorderType, ControlChrome};
use crate::components::padding::{Padding, inset_rect};
use crate::text::screen_width;
use crate::themes::{THEME_PRIMARY, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, RenderBuffer, SizeConstraint, ThemeBinding, Themed, UiRawEvent,
};

#[derive(Clone, Debug)]
pub struct ChipState {
    pub text: String,
    pub text_style: Style,
    pub background_style: Style,
    pub alignment: Alignment,
    pub padding: Padding,
}

#[derive(Clone, Debug)]
pub struct Chip<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: ChipState,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    theme_binding: ThemeBinding,
}

impl<Id: Clone + Eq + Hash + 'static> Chip<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: ChipState {
                text: String::new(),
                text_style: Style::default(),
                background_style: Style::default(),
                alignment: Alignment::Left,
                padding: Padding::default(),
            },
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.chip.border"),
            size_constraint: SizeConstraint::default(),
            theme_binding: ThemeBinding::default(),
        }
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme.clone());
        self.apply_theme_to_self(theme);
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.state.text = text.into();
        self
    }

    pub fn with_text_style(mut self, text_style: Style) -> Self {
        self.state.text_style = text_style;
        self
    }

    pub fn with_text_color(mut self, color: Color) -> Self {
        self.state.text_style = self.state.text_style.fg(color);
        self
    }

    pub fn with_background_style(mut self, background_style: Style) -> Self {
        self.state.background_style = background_style;
        self
    }

    pub fn with_background_color(mut self, color: Color) -> Self {
        self.state.background_style = self.state.background_style.bg(color);
        self.state.text_style = self.state.text_style.bg(color);
        self
    }

    pub fn with_alignment(mut self, alignment: Alignment) -> Self {
        self.state.alignment = alignment;
        self
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
        self
    }

    pub fn with_no_border(mut self) -> Self {
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_border_type(BorderType::None),
        );
        self
    }

    pub fn with_width(mut self, width: u16) -> Self {
        self.size_constraint = self.size_constraint.with_width(width);
        self
    }

    pub fn with_height(mut self, height: u16) -> Self {
        self.size_constraint = self.size_constraint.with_height(height);
        self
    }

    pub fn with_size(mut self, width: Option<u16>, height: Option<u16>) -> Self {
        self.size_constraint = SizeConstraint::new(width, height);
        self
    }

    pub fn preferred_width(&self) -> u16 {
        text_width(&self.state.text)
            .saturating_add(self.state.padding.width_overhead())
            .max(1)
    }

    pub fn preferred_height(&self) -> u16 {
        1u16.saturating_add(self.state.padding.height_overhead())
            .max(1)
    }
}

impl<Id: Clone + Eq + Hash + 'static + Default> Default for Chip<Id> {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for Chip<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for Chip<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for Chip<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        self.render_buffer_with_context(area, frame.buffer_mut(), ctx);
    }
}

impl<Id: Clone + Eq + Hash + 'static> RenderBuffer for Chip<Id> {
    fn render_buffer_with_context(&self, area: Rect, buf: &mut Buffer, ctx: &ComponentContext) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(resolved_theme);
        let outer = inset_rect(area, resolved.state.padding.margin);
        if outer.width == 0 || outer.height == 0 {
            return;
        }

        let Some(content_outer) = resolved
            .chrome
            .border()
            .content_area(outer, resolved.chrome.visual())
        else {
            return;
        };
        Paragraph::new("")
            .style(resolved.state.background_style)
            .render(outer, buf);

        let inner = inset_rect(content_outer, resolved.state.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }

        let text = Paragraph::new(resolved.state.text.clone())
            .style(resolved.state.text_style)
            .alignment(resolved.state.alignment);
        text.render(inner, buf);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for Chip<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            self.size_constraint.apply_to(ComponentSize::new(
                self.preferred_width(),
                self.preferred_height(),
            ))
        })
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for Chip<Id> {
    fn set_focused(&mut self, _focused: bool) {}

    fn can_focus(&self) -> bool {
        false
    }
}

impl<Id: Clone + Eq + Hash + 'static> HandleEvent for Chip<Id> {
    fn handle_event(
        &mut self,
        _area: Rect,
        _event: UiRawEvent,
        _bus: &mut EventBus,
    ) -> EventResult {
        EventResult::Bubble
    }
}

fn text_width(text: &str) -> u16 {
    screen_width(text).min(u16::MAX as usize) as u16
}

impl<Id: Clone + Eq + Hash + 'static> Chip<Id> {
    fn apply_theme_to_self(&mut self, theme: Theme) {
        let primary = theme.fgbg_or_default(THEME_PRIMARY);
        self.state.text_style = Style::default().fg(primary.fg).bg(primary.bg);
        self.state.background_style = Style::default().bg(primary.bg);
    }
}
use crate::system::EventBus;
