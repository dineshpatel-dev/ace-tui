use std::hash::Hash;

use ratatui::buffer::Buffer;
use ratatui::layout::Alignment;
use ratatui::style::Style;
use ratatui::widgets::Wrap;
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;

use crate::components::border::{BorderPreset, BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::components::padding::{inset_rect, Padding};
use crate::system::{TooltipBehavior, TooltipTarget};
use crate::themes::{Theme, THEME_BORDER, THEME_BORDER_FOCUS, THEME_NORMAL};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, RenderBuffer, SetValue, SizeConstraint, ThemeBinding, ThemeOverrideSet,
    Themed, UiRawEvent, paint_horizontal_gradient_background,
};

#[derive(Clone, Debug)]
pub struct LabelState {
    pub text: String,
    pub text_style: Style,
    pub alignment: Alignment,
    pub wrap: bool,
    pub padding: Padding,
}

#[derive(Clone, Debug)]
pub struct Label<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: LabelState,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    theme_binding: ThemeBinding,
    overrides: ThemeOverrideSet,
    tooltip: TooltipBehavior,
}

const OVERRIDE_TEXT_STYLE: &str = "text_style";
const OVERRIDE_PADDING: &str = "padding";

impl<Id: Clone + Eq + Hash + 'static> Label<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: LabelState {
                text: String::new(),
                text_style: Style::default(),
                alignment: Alignment::Left,
                wrap: false,
                padding: Padding::default(),
            },
            chrome: ControlChrome::from_style(
                BorderStyle::from_preset(BorderPreset::None).with_border_type(BorderType::None),
            )
            .with_theme_prefix("system.label.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            theme_binding: ThemeBinding::default(),
            overrides: ThemeOverrideSet::default(),
            tooltip: TooltipBehavior::default(),
        }
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme.clone());
        self.apply_theme_to_self(theme);
        self
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.chrome.border_mut().set_title(title);
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.state.text = text.into();
        self
    }

    pub fn with_tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = self.tooltip.with_text(text);
        self
    }

    pub fn with_tooltip_delay_ms(mut self, delay_ms: u16) -> Self {
        self.tooltip = self.tooltip.with_delay_ms(delay_ms);
        self
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.state.text = text.into();
    }

    pub fn with_border(mut self, border: BorderStyle) -> Self {
        self.chrome.set_visual(border);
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

    pub fn with_text_style(mut self, text_style: Style) -> Self {
        self.state.text_style = text_style;
        self.overrides.mark(OVERRIDE_TEXT_STYLE);
        self
    }

    pub fn with_alignment(mut self, alignment: Alignment) -> Self {
        self.state.alignment = alignment;
        self
    }

    pub fn with_wrap(mut self, wrap: bool) -> Self {
        self.state.wrap = wrap;
        self
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
        self.overrides.mark(OVERRIDE_PADDING);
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

    pub fn tooltip_at(&self, area: ratatui::layout::Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        self.tooltip.target_at(self.id.clone(), area, column, row)
    }
}

pub fn draw_label(
    frame: &mut Frame<'_>,
    area: ratatui::layout::Rect,
    state: &LabelState,
    border: &BorderStyle,
) {
    draw_label_buffer(area, frame.buffer_mut(), state, border);
}

pub fn draw_label_buffer(
    area: ratatui::layout::Rect,
    buf: &mut Buffer,
    state: &LabelState,
    border: &BorderStyle,
) {
    let outer = inset_rect(area, state.padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return;
    }

    if border.has_border() {
        let Some(inner) = border.render_buffer(buf, outer) else {
            return;
        };
        let inner = inset_rect(inner, state.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        let p = Paragraph::new(state.text.clone())
            .style(state.text_style)
            .alignment(state.alignment);
        if state.wrap {
            p.wrap(Wrap { trim: false }).render(inner, buf);
        } else {
            p.render(inner, buf);
        }
    } else {
        let inner = inset_rect(outer, state.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        let p = Paragraph::new(state.text.clone())
            .style(state.text_style)
            .alignment(state.alignment);
        if state.wrap {
            p.wrap(Wrap { trim: false }).render(inner, buf);
        } else {
            p.render(inner, buf);
        }
    }
}

fn without_background(style: Style) -> Style {
    Style { bg: None, ..style }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for Label<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for Label<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for Label<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn can_focus(&self) -> bool {
        false
    }
}

impl<Id: Clone + Eq + Hash + 'static> HandleEvent for Label<Id> {
    fn handle_event(
        &mut self,
        _area: ratatui::layout::Rect,
        _event: UiRawEvent,
        _bus: &mut EventBus,
    ) -> EventResult {
        EventResult::Bubble
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for Label<Id> {
    fn render_with_context(
        &self,
        frame: &mut Frame<'_>,
        area: ratatui::layout::Rect,
        ctx: &ComponentContext,
    ) {
        self.render_buffer_with_context(area, frame.buffer_mut(), ctx);
    }
}

impl<Id: Clone + Eq + Hash + 'static> RenderBuffer for Label<Id> {
    fn render_buffer_with_context(
        &self,
        area: ratatui::layout::Rect,
        buf: &mut Buffer,
        ctx: &ComponentContext,
    ) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(resolved_theme.clone());
        let border = if resolved.focused {
            resolved.chrome.resolved_visual(&resolved_theme, true, false)
        } else {
            resolved.chrome.resolved_visual(&resolved_theme, resolved.focused, false)
        }
        .with_title(resolved.chrome.border().title_text().unwrap_or(""));
        let gradient = if !border.has_border() {
            ctx.horizontal_gradient
        } else {
            None
        };
        if gradient.is_some() {
            resolved.state.text_style = without_background(resolved.state.text_style);
        }
        draw_label_buffer(area, buf, &resolved.state, &border);
        if let Some(gradient) = gradient {
            paint_horizontal_gradient_background(
                buf,
                area,
                gradient,
                resolved.state.text_style.bg.unwrap_or(resolved_theme.fgbg_or_default(THEME_NORMAL).bg),
            );
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for Label<Id> {
fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
        let text_lines = if self.state.wrap {
            2u16
        } else {
            1u16
        };
        let text_width = self.state.text.chars().count().min(u16::MAX as usize) as u16;
        let title_width = self
            .chrome
            .border()
            .title_text()
            .unwrap_or("")
            .chars()
            .count()
            .min(u16::MAX as usize) as u16;
        let mut width = text_width.max(title_width);
        let mut height = text_lines;

        width = width
            .saturating_add(self.state.padding.padding.left)
            .saturating_add(self.state.padding.padding.right)
            .saturating_add(self.state.padding.margin.left)
            .saturating_add(self.state.padding.margin.right);
        height = height
            .saturating_add(self.state.padding.padding.top)
            .saturating_add(self.state.padding.padding.bottom)
            .saturating_add(self.state.padding.margin.top)
            .saturating_add(self.state.padding.margin.bottom);

        if self.chrome.visual().has_border() {
            width = width.saturating_add(2);
            height = height.saturating_add(2);
        }

        self.size_constraint
            .apply_to(ComponentSize::new(width.max(1), height.max(1)))
    
        })
    }}

impl<Id: Clone + Eq + Hash + 'static> SetValue for Label<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        match value {
            ComponentValue::Text(text) => {
                self.state.text = text;
                true
            }
            _ => false,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for Label<Id> {
    fn value(&self) -> ComponentValue {
        ComponentValue::Text(self.state.text.clone())
    }
}

impl<Id: Clone + Eq + Hash + 'static> Label<Id> {
    fn apply_theme_to_self(&mut self, theme: Theme) {
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_style(Style::default().fg(theme.fgbg_or_default(THEME_BORDER).fg))
                .with_theme(&theme),
        );
        self.chrome.set_focused_border_style(
            Style::default().fg(theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
        );
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        if !self.overrides.has(OVERRIDE_TEXT_STYLE) {
            self.state.text_style = Style::default().fg(normal.fg).bg(normal.bg);
        }
    }
}


use crate::system::EventBus;


