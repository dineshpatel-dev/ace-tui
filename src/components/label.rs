use std::hash::Hash;
use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Alignment;
use ratatui::style::Style;
use ratatui::widgets::Wrap;
use ratatui::widgets::{Paragraph, Widget};

use crate::components::border::{
    BorderPreset, BorderPropagation, BorderStyle, BorderType, ControlChrome,
};
use crate::components::padding::{Padding, inset_rect};
use crate::prelude::BorderPropagation::Local;
use crate::system::{Id as CoreId, TooltipBehavior, TooltipTarget};
use crate::text::screen_width;
use crate::themes::{THEME_BORDER, THEME_BORDER_FOCUS, THEME_NORMAL, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, RenderBuffer, SetValue, SizeConstraint, ThemeBinding,
    ThemeOverrideSet, Themed, UiAction, UiActionPayload, UiComponentEvent, UiComponentType,
    UiRawEvent, paint_horizontal_gradient_background,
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
    hovered: bool,
    focusable: bool,
    theme_binding: ThemeBinding,
    overrides: ThemeOverrideSet,
    pending_actions: Vec<UiAction>,
    last_left_click: Option<Instant>,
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
            hovered: false,
            focusable: false,
            theme_binding: ThemeBinding::default(),
            overrides: ThemeOverrideSet::default(),
            pending_actions: Vec::new(),
            last_left_click: None,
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

    pub fn with_no_border(self) -> Self {
        self.with_border_type(BorderType::None, Local)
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

    pub fn with_focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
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

    pub fn tooltip_at(
        &self,
        area: ratatui::layout::Rect,
        column: u16,
        row: u16,
    ) -> Option<TooltipTarget<Id>> {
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
        fill_rect(buf, inner, state.text_style);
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
        fill_rect(buf, inner, state.text_style);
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

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Focusable for Label<Id> {
    fn set_focused(&mut self, focused: bool) {
        if self.focused == focused {
            return;
        }
        self.focused = focused;
        self.pending_actions.push(UiAction::ComponentEvent {
            component: UiComponentType::Label,
            id: self.id.clone().into(),
            event: if focused {
                UiComponentEvent::Focused
            } else {
                UiComponentEvent::Blurred
            },
            payload: UiActionPayload::default().with_text(self.state.text.clone()),
        });
    }

    fn can_focus(&self) -> bool {
        self.focusable
    }
}

fn fill_rect(buf: &mut Buffer, area: ratatui::layout::Rect, style: Style) {
    for y in area.y..area.y.saturating_add(area.height) {
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_symbol(" ");
                cell.set_style(style);
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> HandleEvent for Label<Id> {
    fn handle_event(
        &mut self,
        area: ratatui::layout::Rect,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        match event {
            UiRawEvent::Activate => {
                if self.focused {
                    bus.publish(UiAction::ComponentEvent {
                        component: UiComponentType::Label,
                        id: self.id.clone().into(),
                        event: UiComponentEvent::Clicked,
                        payload: UiActionPayload::default().with_text(self.state.text.clone()),
                    });
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                if self.handles_pointer(area, column, row) {
                    let now = Instant::now();
                    bus.publish(UiAction::ComponentEvent {
                        component: UiComponentType::Label,
                        id: self.id.clone().into(),
                        event: UiComponentEvent::Clicked,
                        payload: UiActionPayload::default().with_text(self.state.text.clone()),
                    });
                    if self
                        .last_left_click
                        .is_some_and(|last| now.duration_since(last) <= Duration::from_millis(500))
                    {
                        bus.publish(UiAction::ComponentEvent {
                            component: UiComponentType::Label,
                            id: self.id.clone().into(),
                            event: UiComponentEvent::DoubleClicked,
                            payload: UiActionPayload::default().with_text(self.state.text.clone()),
                        });
                        self.last_left_click = None;
                    } else {
                        self.last_left_click = Some(now);
                    }
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDownRight { column, row } => {
                if self.handles_pointer(area, column, row) {
                    bus.publish(UiAction::ComponentEvent {
                        component: UiComponentType::Label,
                        id: self.id.clone().into(),
                        event: UiComponentEvent::RightClicked,
                        payload: UiActionPayload::default().with_text(self.state.text.clone()),
                    });
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseMove { column, row } => {
                let next_hovered = self.handles_pointer(area, column, row);
                if !self.hovered && next_hovered {
                    bus.publish(UiAction::ComponentEvent {
                        component: UiComponentType::Label,
                        id: self.id.clone().into(),
                        event: UiComponentEvent::Hovered,
                        payload: UiActionPayload::default().with_text(self.state.text.clone()),
                    });
                }
                self.hovered = next_hovered;
                if self.hovered {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            _ => EventResult::Bubble,
        }
    }

    fn drain_actions(&mut self) -> Vec<UiAction> {
        std::mem::take(&mut self.pending_actions)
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
            resolved
                .chrome
                .resolved_visual(&resolved_theme, true, false)
        } else {
            resolved
                .chrome
                .resolved_visual(&resolved_theme, resolved.focused, false)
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
                resolved
                    .state
                    .text_style
                    .bg
                    .unwrap_or(resolved_theme.fgbg_or_default(THEME_NORMAL).bg),
            );
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for Label<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            let text_lines = if self.state.wrap { 2u16 } else { 1u16 };
            let text_width = screen_width(&self.state.text).min(u16::MAX as usize) as u16;
            let title_width = screen_width(self.chrome.border().title_text().unwrap_or(""))
                .min(u16::MAX as usize) as u16;
            let mut width = text_width.max(title_width);
            let mut height = text_lines;

            width = width
                .saturating_add(self.state.padding.width_overhead())
                .saturating_add(self.chrome.visual().width_overhead());
            height = height
                .saturating_add(self.state.padding.height_overhead())
                .saturating_add(self.chrome.visual().height_overhead());

            self.size_constraint
                .apply_to(ComponentSize::new(width.max(1), height.max(1)))
        })
    }
}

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
