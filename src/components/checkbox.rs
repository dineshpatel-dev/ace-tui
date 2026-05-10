use std::hash::Hash;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Alignment;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::components::border::{BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::components::label::{LabelState, draw_label_buffer};
use crate::components::padding::{Padding, inset_rect};
use crate::system::{EventBus, TooltipBehavior, TooltipTarget};
use crate::text::screen_width;
use crate::themes::{THEME_BORDER, THEME_BORDER_FOCUS, THEME_NORMAL, Theme, ThemeScope};
use crate::traits::{
    Click, Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable,
    GetValue, HandleEvent, Identified, Render, RenderBuffer, SetValue, SizeConstraint,
    ThemeBinding, Themed, UiRawEvent,
};

const DEFAULT_CHECKBOX_GLYPH_CHECKED: &str = "\u{2714} ";
const DEFAULT_CHECKBOX_GLYPH_UNCHECKED: &str = "[]";

#[derive(Clone, Debug)]
pub enum CheckboxLabel {
    Text(String),
    Component(LabelState),
}

#[derive(Clone, Debug)]
pub struct CheckboxState {
    pub label: CheckboxLabel,
    pub checked: bool,
    pub alignment: Alignment,
    pub padding: Padding,
}

#[derive(Clone, Debug)]
pub struct CheckBox<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: CheckboxState,
    theme_scope: ThemeScope,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    hovered: bool,
    theme_binding: ThemeBinding,
    tooltip: TooltipBehavior,
}

impl<Id: Clone + Eq + Hash + 'static> CheckBox<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: CheckboxState {
                label: CheckboxLabel::Text(String::new()),
                checked: false,
                alignment: Alignment::Left,
                padding: Padding::default(),
            },
            theme_scope: ThemeScope::new("system.checkbox"),
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.checkbox.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            hovered: false,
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

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.state.label = CheckboxLabel::Text(label.into());
        self
    }

    pub fn with_label_component(mut self, label: LabelState) -> Self {
        self.state.label = CheckboxLabel::Component(label);
        self
    }

    pub fn with_checked(mut self, checked: bool) -> Self {
        self.state.checked = checked;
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

    pub fn with_border_style(mut self, border_style: Style) -> Self {
        self.chrome
            .set_visual(self.chrome.visual().clone().with_style(border_style));
        self
    }

    pub fn with_focused_border_style(mut self, border_style: Style) -> Self {
        self.chrome.set_focused_border_style(border_style);
        self
    }

    pub fn with_text_style(mut self, text_style: Style) -> Self {
        self.theme_scope.set_style("label.default", text_style);
        self
    }

    pub fn with_check_style(mut self, check_style: Style) -> Self {
        self.theme_scope.set_style("glyph.default", check_style);
        self.theme_scope.set_style("glyph.selected", check_style);
        self
    }

    pub fn with_checked_glyph(mut self, glyph: impl Into<String>) -> Self {
        self.theme_scope.set(
            "glyph.selected.glyph",
            crate::themes::ThemeValue::Text(glyph.into()),
        );
        self
    }

    pub fn with_unchecked_glyph(mut self, glyph: impl Into<String>) -> Self {
        self.theme_scope.set(
            "glyph.default.glyph",
            crate::themes::ThemeValue::Text(glyph.into()),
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

    pub fn is_checked(&self) -> bool {
        self.state.checked
    }

    pub fn preferred_width(&self) -> u16 {
        let label_width = match &self.state.label {
            CheckboxLabel::Text(label) => text_width(label),
            CheckboxLabel::Component(label) => label_preferred_width(label),
        };
        let glyph_width = checkbox_glyph_width(&self.theme_scope);
        let content_width = glyph_width.saturating_add(label_width);
        let title_width = text_width(self.chrome.border().title_text().unwrap_or(""));
        let inner_width = content_width.max(title_width);
        let border = self
            .chrome
            .resolved_visual(&crate::themes::Theme::default(), false, false);
        inner_width
            .saturating_add(self.state.padding.width_overhead())
            .saturating_add(border.width_overhead())
            .max(1)
    }

    pub fn tooltip_at(&self, area: Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        self.tooltip.target_at(self.id.clone(), area, column, row)
    }

    pub fn preferred_height(&self) -> u16 {
        let border = self
            .chrome
            .resolved_visual(&crate::themes::Theme::default(), false, false);
        let mut height = 1u16.saturating_add(self.state.padding.height_overhead());

        if border.has_border() {
            height = height.saturating_add(border.height_overhead());
        } else if self.chrome.border().title_text().is_some() {
            height = height.saturating_add(1);
        }

        height.max(1)
    }
}

impl<Id: Clone + Eq + Hash + 'static + Default> Default for CheckBox<Id> {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for CheckBox<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Click for CheckBox<Id> {
    fn click(&mut self) {
        self.state.checked = !self.state.checked;
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for CheckBox<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for CheckBox<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> HandleEvent for CheckBox<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, _bus: &mut EventBus) -> EventResult {
        match event {
            UiRawEvent::Activate => {
                if self.focused {
                    self.click();
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::KeyPress(key) => {
                if !self.focused {
                    return EventResult::Bubble;
                }
                match key.code {
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        self.click();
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
                let outer = inset_rect(area, self.state.padding.margin);
                let Some(content_area) = self
                    .chrome
                    .border()
                    .content_area(outer, self.chrome.visual())
                else {
                    return EventResult::Bubble;
                };
                let inner = inset_rect(content_area, self.state.padding.padding);
                if point_in_rect(column, row, inner) {
                    self.click();
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            _ => EventResult::Bubble,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for CheckBox<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        self.render_buffer_with_context(area, frame.buffer_mut(), ctx);
    }
}

impl<Id: Clone + Eq + Hash + 'static> RenderBuffer for CheckBox<Id> {
    fn render_buffer_with_context(&self, area: Rect, buf: &mut Buffer, ctx: &ComponentContext) {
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
        let Some(content_area) = resolved.chrome.border().content_area(outer, &border) else {
            return;
        };
        if !border.has_border() && resolved.chrome.border().title_text().is_some() {
            let title_area = Rect::new(outer.x, outer.y, outer.width, 1);
            let title_style = if resolved.hovered && !resolved.focused {
                resolved
                    .theme_scope
                    .style_or(&resolved_theme, "label.default", Style::default())
                    .add_modifier(Modifier::BOLD)
            } else {
                resolved
                    .theme_scope
                    .style_or(&resolved_theme, "label.default", Style::default())
            };
            let title = Paragraph::new(Line::from(Span::styled(
                resolved
                    .chrome
                    .border()
                    .title_text()
                    .unwrap_or("")
                    .to_string(),
                title_style,
            )))
            .alignment(Alignment::Left);
            title.render(title_area, buf);
        } else if border.render_buffer(buf, outer).is_none() {
            return;
        }
        let inner = inset_rect(content_area, resolved.state.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        let hovered_state = resolved.state.clone();
        let mut hovered_scope = resolved.theme_scope.clone();
        if resolved.hovered && !resolved.focused {
            hovered_scope.set_style(
                "label.default",
                hovered_scope
                    .style_or(&resolved_theme, "label.default", Style::default())
                    .add_modifier(Modifier::BOLD),
            );
            hovered_scope.set_style(
                "glyph.default",
                hovered_scope
                    .style_or(&resolved_theme, "glyph.default", Style::default())
                    .add_modifier(Modifier::BOLD),
            );
            hovered_scope.set_style(
                "glyph.selected",
                hovered_scope
                    .style_or(&resolved_theme, "glyph.selected", Style::default())
                    .add_modifier(Modifier::BOLD),
            );
        }
        draw_checkbox_buffer(inner, buf, &hovered_state, &hovered_scope, &resolved_theme);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for CheckBox<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            self.size_constraint.apply_to(ComponentSize::new(
                self.preferred_width(),
                self.preferred_height(),
            ))
        })
    }
}

impl<Id: Clone + Eq + Hash + 'static> SetValue for CheckBox<Id> {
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

impl<Id: Clone + Eq + Hash + 'static> GetValue for CheckBox<Id> {
    fn value(&self) -> ComponentValue {
        ComponentValue::Numeric(i64::from(self.state.checked))
    }
}

pub fn draw_checkbox(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &CheckboxState,
    theme_scope: &ThemeScope,
    theme: &Theme,
) {
    draw_checkbox_buffer(area, frame.buffer_mut(), state, theme_scope, theme);
}

pub fn draw_checkbox_buffer(
    area: Rect,
    buf: &mut Buffer,
    state: &CheckboxState,
    theme_scope: &ThemeScope,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let glyph = if state.checked {
        theme_scope.text_or(
            theme,
            "glyph.selected.glyph",
            DEFAULT_CHECKBOX_GLYPH_CHECKED,
        )
    } else {
        theme_scope.text_or(
            theme,
            "glyph.default.glyph",
            DEFAULT_CHECKBOX_GLYPH_UNCHECKED,
        )
    };
    let text_style = theme_scope.style_or(theme, "label.default", Style::default());
    let check_style = if state.checked {
        theme_scope.style_or(theme, "glyph.selected", Style::default())
    } else {
        theme_scope.style_or(theme, "glyph.default", Style::default())
    };

    match &state.label {
        CheckboxLabel::Text(label) => {
            let separator_style = if state.checked {
                check_style
            } else {
                check_style.add_modifier(Modifier::DIM)
            };
            let line = Line::from(vec![
                Span::styled(glyph.to_string(), check_style),
                Span::styled(" ", separator_style),
                Span::styled(label.clone(), text_style),
            ]);
            let p = Paragraph::new(line).alignment(state.alignment);
            p.render(area, buf);
        }
        CheckboxLabel::Component(label) => {
            let glyph_only_width = screen_width(&theme_scope.text_or(
                theme,
                "glyph.selected.glyph",
                DEFAULT_CHECKBOX_GLYPH_CHECKED,
            ))
            .max(screen_width(&theme_scope.text_or(
                theme,
                "glyph.default.glyph",
                DEFAULT_CHECKBOX_GLYPH_UNCHECKED,
            )))
            .min(u16::MAX as usize) as u16;
            let glyph_area = Rect::new(
                area.x,
                area.y,
                glyph_only_width.min(area.width),
                area.height,
            );
            let glyph_widget =
                Paragraph::new(Line::from(Span::styled(glyph.to_string(), check_style)))
                    .alignment(Alignment::Left);
            glyph_widget.render(glyph_area, buf);

            let separator_area = Rect::new(
                area.x.saturating_add(glyph_area.width),
                area.y,
                area.width.saturating_sub(glyph_area.width).min(1),
                area.height,
            );
            if separator_area.width > 0 {
                let separator_style = if state.checked {
                    check_style
                } else {
                    check_style.add_modifier(Modifier::DIM)
                };
                Paragraph::new(Line::from(Span::styled(" ", separator_style)))
                    .alignment(Alignment::Left)
                    .render(separator_area, buf);
            }

            let label_area = Rect::new(
                area.x
                    .saturating_add(glyph_area.width)
                    .saturating_add(separator_area.width),
                area.y,
                area.width
                    .saturating_sub(glyph_area.width)
                    .saturating_sub(separator_area.width),
                area.height,
            );
            if label_area.width == 0 || label_area.height == 0 {
                return;
            }
            draw_label_buffer(
                label_area,
                buf,
                label,
                &BorderStyle::from_preset(crate::components::border::BorderPreset::None),
            );
        }
    }
}

fn label_preferred_width(label: &LabelState) -> u16 {
    let label_text_width = text_width(&label.text);
    let inner_width = label_text_width;
    let padded_width = inner_width
        .saturating_add(label.padding.padding.left)
        .saturating_add(label.padding.padding.right);
    padded_width
        .saturating_add(label.padding.margin.left)
        .saturating_add(label.padding.margin.right)
}

fn text_width(text: &str) -> u16 {
    screen_width(text).min(u16::MAX as usize) as u16
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

impl<Id: Clone + Eq + Hash + 'static> CheckBox<Id> {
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
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        if !self.theme_scope.has("label.default.fg") {
            self.theme_scope.set_style(
                "label.default",
                Style::default().fg(normal.fg).bg(normal.bg),
            );
        }
        let glyph_default_style = self.theme_scope.style_or(
            &theme,
            "glyph.default",
            Style::default().fg(Color::Gray).bg(Color::Rgb(32, 32, 32)),
        );
        if !self.theme_scope.has("glyph.default.fg") {
            self.theme_scope
                .set_style("glyph.default", glyph_default_style);
        }
        if !self.theme_scope.has("glyph.selected.fg") {
            self.theme_scope.set_style(
                "glyph.selected",
                self.theme_scope
                    .style_or(&theme, "glyph.selected", glyph_default_style),
            );
        }
        if !self.theme_scope.has("glyph.selected.glyph") {
            self.theme_scope.set(
                "glyph.selected.glyph",
                crate::themes::ThemeValue::Text(self.theme_scope.text_or(
                    &theme,
                    "glyph.selected.glyph",
                    DEFAULT_CHECKBOX_GLYPH_CHECKED,
                )),
            );
        }
        if !self.theme_scope.has("glyph.default.glyph") {
            self.theme_scope.set(
                "glyph.default.glyph",
                crate::themes::ThemeValue::Text(self.theme_scope.text_or(
                    &theme,
                    "glyph.default.glyph",
                    DEFAULT_CHECKBOX_GLYPH_UNCHECKED,
                )),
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

fn checkbox_glyph_width(theme_scope: &ThemeScope) -> u16 {
    screen_width(&theme_scope.text_or(
        &Theme::default(),
        "glyph.selected.glyph",
        DEFAULT_CHECKBOX_GLYPH_CHECKED,
    ))
    .saturating_add(1)
    .min(u16::MAX as usize) as u16
}
