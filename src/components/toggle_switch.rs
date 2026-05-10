use std::hash::Hash;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::components::border::{BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::components::padding::{Padding, inset_rect};
use crate::system::{EventBus, Id as CoreId, TooltipBehavior, TooltipTarget};
use crate::themes::{THEME_BORDER, THEME_BORDER_FOCUS, THEME_FOCUS_MODIFIERS, Theme, ThemeScope};
use crate::traits::{
    Click, Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable,
    GetValue, HandleEvent, Identified, Render, RenderBuffer, SetValue, SizeConstraint,
    ThemeBinding, Themed, UiAction, UiRawEvent,
};

const DEFAULT_ON_TEXT: &str = "   \u{25CF}";
const DEFAULT_OFF_TEXT: &str = "\u{25CF}   ";

#[derive(Clone, Debug)]
pub struct ToggleSwitchState {
    pub checked: bool,
    pub alignment: Alignment,
    pub padding: Padding,
}

#[derive(Clone, Debug)]
pub struct ToggleSwitch<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: ToggleSwitchState,
    theme_scope: ThemeScope,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    hovered: bool,
    disabled: bool,
    theme_binding: ThemeBinding,
    tooltip: TooltipBehavior,
}

impl<Id: Clone + Eq + Hash + 'static> ToggleSwitch<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: ToggleSwitchState {
                checked: false,
                alignment: Alignment::Center,
                padding: Padding::default(),
            },
            theme_scope: ThemeScope::new("system.toggle"),
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.toggle.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            hovered: false,
            disabled: false,
            theme_binding: ThemeBinding::default(),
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

    pub fn with_checked(mut self, checked: bool) -> Self {
        self.state.checked = checked;
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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

    pub fn with_on_text(mut self, text: impl Into<String>) -> Self {
        self.theme_scope
            .set("on.glyph", crate::themes::ThemeValue::Text(text.into()));
        self
    }

    pub fn with_off_text(mut self, text: impl Into<String>) -> Self {
        self.theme_scope.set(
            "default.glyph",
            crate::themes::ThemeValue::Text(text.into()),
        );
        self
    }

    pub fn with_alignment(mut self, alignment: Alignment) -> Self {
        self.state.alignment = alignment;
        self
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
        self.theme_scope.set(
            "default.padding",
            crate::themes::ThemeValue::Padding(padding),
        );
        self
    }

    pub fn with_on_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("on", style);
        self
    }

    pub fn with_off_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("default", style);
        self
    }

    pub fn with_on_focus_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("on.focus", style);
        self
    }

    pub fn with_off_focus_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("focus", style);
        self
    }

    pub fn with_on_hover_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("on.highlighted", style);
        self
    }

    pub fn with_off_hover_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("highlighted", style);
        self
    }

    pub fn with_on_disabled_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("on.disabled", style);
        self
    }

    pub fn with_off_disabled_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("disabled", style);
        self
    }

    pub fn with_focus_modifiers(mut self, modifiers: Modifier) -> Self {
        self.theme_scope.set(
            "focus.modifier",
            crate::themes::ThemeValue::Modifier(modifiers),
        );
        self
    }

    pub fn with_border(mut self, border: BorderStyle) -> Self {
        self.chrome.set_visual(border);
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

    pub fn with_width(mut self, width: u16) -> Self {
        self.size_constraint = self.size_constraint.with_width(width);
        self
    }

    pub fn with_height(mut self, height: u16) -> Self {
        self.size_constraint = self.size_constraint.with_height(height);
        self
    }

    pub fn is_checked(&self) -> bool {
        self.state.checked
    }

    fn text(&self) -> String {
        if self.state.checked {
            self.theme_scope
                .text_or(&Theme::default(), "on.glyph", DEFAULT_ON_TEXT)
        } else {
            self.theme_scope
                .text_or(&Theme::default(), "default.glyph", DEFAULT_OFF_TEXT)
        }
    }

    fn style(&self) -> Style {
        let mut style = if self.disabled {
            if self.state.checked {
                self.theme_scope
                    .style_or(&Theme::default(), "on.disabled", Style::default())
            } else {
                self.theme_scope
                    .style_or(&Theme::default(), "disabled", Style::default())
            }
        } else if self.focused {
            if self.state.checked {
                self.theme_scope
                    .style_or(&Theme::default(), "on.focus", Style::default())
            } else {
                self.theme_scope
                    .style_or(&Theme::default(), "focus", Style::default())
            }
        } else if self.hovered {
            if self.state.checked {
                self.theme_scope
                    .style_or(&Theme::default(), "on.highlighted", Style::default())
            } else {
                self.theme_scope
                    .style_or(&Theme::default(), "highlighted", Style::default())
            }
        } else if self.state.checked {
            self.theme_scope
                .style_or(&Theme::default(), "on", Style::default())
        } else {
            self.theme_scope
                .style_or(&Theme::default(), "default", Style::default())
        };

        if self.focused && !self.disabled {
            style = style.add_modifier(self.theme_scope.modifier_or(
                &Theme::default(),
                "focus.modifier",
                Modifier::empty(),
            ));
        }
        style
    }

    fn is_switch_style(&self) -> bool {
        self.theme_scope
            .text_or(&Theme::default(), "on.glyph", DEFAULT_ON_TEXT)
            == DEFAULT_ON_TEXT
            && self
                .theme_scope
                .text_or(&Theme::default(), "default.glyph", DEFAULT_OFF_TEXT)
                == DEFAULT_OFF_TEXT
    }

    fn emit_changed(&self, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        bus.publish(UiAction::ToggleChanged {
            id: self.id.clone().into(),
            checked: self.state.checked,
        });
    }

    pub fn tooltip_at(&self, area: Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        self.tooltip.target_at(self.id.clone(), area, column, row)
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for ToggleSwitch<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Click for ToggleSwitch<Id> {
    fn click(&mut self) {
        self.state.checked = !self.state.checked;
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for ToggleSwitch<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for ToggleSwitch<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> HandleEvent for ToggleSwitch<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        match event {
            UiRawEvent::Activate => {
                if self.focused && !self.disabled {
                    self.click();
                    self.emit_changed(bus);
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::KeyPress(key) => {
                if !self.focused || self.disabled {
                    return EventResult::Bubble;
                }
                match key.code {
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        self.click();
                        self.emit_changed(bus);
                        EventResult::Handled
                    }
                    _ => EventResult::Bubble,
                }
            }
            UiRawEvent::MouseMove { column, row } => {
                self.hovered = point_in_rect(column, row, area);
                if self.hovered {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                if self.disabled {
                    return EventResult::Bubble;
                }
                let outer = inset_rect(area, self.state.padding.margin);
                let Some(content_area) = self
                    .chrome
                    .visual()
                    .content_area_with_title(outer, self.chrome.border().title_text().is_some())
                else {
                    return EventResult::Bubble;
                };
                let inner = inset_rect(content_area, self.state.padding.padding);
                if point_in_rect(column, row, inner) {
                    self.click();
                    self.emit_changed(bus);
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            _ => EventResult::Bubble,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for ToggleSwitch<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        self.render_buffer_with_context(area, frame.buffer_mut(), ctx);
    }
}

impl<Id: Clone + Eq + Hash + 'static> RenderBuffer for ToggleSwitch<Id> {
    fn render_buffer_with_context(
        &self,
        area: Rect,
        buf: &mut ratatui::buffer::Buffer,
        ctx: &ComponentContext,
    ) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(resolved_theme.clone());
        let border = if resolved.focused || resolved.hovered {
            resolved.chrome.resolved_visual(&resolved_theme, true, true)
        } else {
            resolved
                .chrome
                .resolved_visual(&resolved_theme, resolved.focused, resolved.hovered)
        }
        .with_title(resolved.chrome.border().title_text().unwrap_or(""));
        let outer = inset_rect(area, resolved.state.padding.margin);
        let Some(content_area) =
            border.content_area_with_title(outer, resolved.chrome.border().title_text().is_some())
        else {
            return;
        };
        if !border.has_border() && resolved.chrome.border().title_text().is_some() {
            let title_area = Rect::new(outer.x, outer.y, outer.width, 1);
            Paragraph::new(Line::from(Span::styled(
                resolved
                    .chrome
                    .border()
                    .title_text()
                    .unwrap_or("")
                    .to_string(),
                resolved.style(),
            )))
            .alignment(Alignment::Left)
            .render(title_area, buf);
        } else if border.render_buffer(buf, outer).is_none() {
            return;
        }
        let inner = inset_rect(content_area, resolved.state.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        if resolved.is_switch_style() {
            render_switch(inner, buf, resolved.style(), resolved.state.checked);
        } else {
            buf.set_style(inner, resolved.style());
            Paragraph::new(Line::from(Span::styled(
                resolved.text().to_string(),
                resolved.style(),
            )))
            .alignment(resolved.state.alignment)
            .render(inner, buf);
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for ToggleSwitch<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            let text_width = self
                .theme_scope
                .text_or(&Theme::default(), "on.glyph", DEFAULT_ON_TEXT)
                .chars()
                .count()
                .max(
                    self.theme_scope
                        .text_or(&Theme::default(), "default.glyph", DEFAULT_OFF_TEXT)
                        .chars()
                        .count(),
                )
                .min(u16::MAX as usize) as u16;
            let title_width = self
                .chrome
                .border()
                .title_text()
                .unwrap_or("")
                .chars()
                .count()
                .min(u16::MAX as usize) as u16;
            let inner_width = text_width.max(title_width);
            let border = self.chrome.visual();
            let width = inner_width
                .saturating_add(self.state.padding.width_overhead())
                .saturating_add(border.width_overhead())
                .max(1);

            let mut height = 1u16.saturating_add(self.state.padding.height_overhead());
            if border.has_border() {
                height = height.saturating_add(border.height_overhead());
            } else if self.chrome.border().title_text().is_some() {
                height = height.saturating_add(1);
            }

            self.size_constraint
                .apply_to(ComponentSize::new(width, height.max(1)))
        })
    }
}

impl<Id: Clone + Eq + Hash + 'static> SetValue for ToggleSwitch<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        match value {
            ComponentValue::Numeric(value) => {
                self.state.checked = value != 0;
                true
            }
            ComponentValue::Decimal(value) => {
                self.state.checked = value != 0.0;
                true
            }
            ComponentValue::Text(value) => match value.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => {
                    self.state.checked = true;
                    true
                }
                "false" | "0" | "no" | "off" => {
                    self.state.checked = false;
                    true
                }
                _ => false,
            },
            ComponentValue::Multiple(_) => false,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for ToggleSwitch<Id> {
    fn value(&self) -> ComponentValue {
        ComponentValue::Numeric(i64::from(self.state.checked))
    }
}

impl<Id: Clone + Eq + Hash + 'static> ToggleSwitch<Id> {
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
        self.chrome.set_hovered_border_style(
            Style::default().fg(theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
        );
        if !self.theme_scope.has("on.glyph") {
            self.theme_scope.set(
                "on.glyph",
                crate::themes::ThemeValue::Text(
                    theme.text_or_default("system.toggle.on.glyph", DEFAULT_ON_TEXT),
                ),
            );
        }
        if !self.theme_scope.has("default.glyph") {
            self.theme_scope.set(
                "default.glyph",
                crate::themes::ThemeValue::Text(
                    theme.text_or_default("system.toggle.default.glyph", DEFAULT_OFF_TEXT),
                ),
            );
        }
        if !self.theme_scope.has("on.fg") {
            self.theme_scope
                .set_style("on", fgbg_style(theme.fgbg_or_default("system.toggle.on")));
        }
        if !self.theme_scope.has("default.fg") {
            self.theme_scope.set_style(
                "default",
                fgbg_style(theme.fgbg_or_default("system.toggle.default")),
            );
        }
        if !self.theme_scope.has("on.focus.fg") {
            self.theme_scope.set_style(
                "on.focus",
                fgbg_style(theme.fgbg_or_default("system.toggle.on.focus")),
            );
        }
        if !self.theme_scope.has("focus.fg") {
            self.theme_scope.set_style(
                "focus",
                fgbg_style(theme.fgbg_or_default("system.toggle.focus")),
            );
        }
        if !self.theme_scope.has("on.highlighted.fg") {
            self.theme_scope.set_style(
                "on.highlighted",
                fgbg_style(theme.fgbg_or_default("system.toggle.on.highlighted")),
            );
        }
        if !self.theme_scope.has("highlighted.fg") {
            self.theme_scope.set_style(
                "highlighted",
                fgbg_style(theme.fgbg_or_default("system.toggle.highlighted")),
            );
        }
        if !self.theme_scope.has("on.disabled.fg") {
            self.theme_scope.set_style(
                "on.disabled",
                fgbg_style(theme.fgbg_or_default("system.toggle.on.disabled")),
            );
        }
        if !self.theme_scope.has("disabled.fg") {
            self.theme_scope.set_style(
                "disabled",
                fgbg_style(theme.fgbg_or_default("system.toggle.disabled")),
            );
        }
        if !self.theme_scope.has("focus.modifier") {
            self.theme_scope.set(
                "focus.modifier",
                crate::themes::ThemeValue::Modifier(
                    theme.modifier_or_default(THEME_FOCUS_MODIFIERS),
                ),
            );
        }
        if !self.theme_scope.has("default.padding") {
            self.theme_scope.set(
                "default.padding",
                crate::themes::ThemeValue::Padding(self.state.padding),
            );
        } else {
            self.state.padding =
                self.theme_scope
                    .padding_or(&theme, "default.padding", self.state.padding);
        }
    }
}

fn fgbg_style(colors: crate::themes::FgBg) -> Style {
    Style::default().fg(colors.fg).bg(colors.bg)
}

fn render_switch(area: Rect, buf: &mut ratatui::buffer::Buffer, style: Style, checked: bool) {
    buf.set_style(area, style);
    for y in area.y..area.y.saturating_add(area.height) {
        for x in area.x..area.x.saturating_add(area.width) {
            buf[(x, y)].set_symbol(" ");
        }
    }

    if area.width == 0 {
        return;
    }

    let thumb_width = if area.width >= 6 { 2 } else { 1 };
    let thumb_x = if checked {
        area.x
            .saturating_add(area.width.saturating_sub(thumb_width))
    } else {
        area.x
    };
    let thumb_style = Style::default()
        .fg(style.bg.unwrap_or_default())
        .bg(style.fg.unwrap_or_default());

    for y in area.y..area.y.saturating_add(area.height) {
        for x in thumb_x
            ..thumb_x
                .saturating_add(thumb_width)
                .min(area.x.saturating_add(area.width))
        {
            buf[(x, y)].set_symbol(" ").set_style(thumb_style);
        }
    }
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}
