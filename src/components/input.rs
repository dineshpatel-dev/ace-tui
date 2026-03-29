use std::hash::Hash;

use crossterm::event::{KeyCode, KeyModifiers};
use regex::Regex;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;

use crate::components::border::{
    BorderPreset, BorderPropagation, BorderStyle, BorderType, ComponentBorder, ControlChrome,
};
use crate::components::padding::{inset_rect, Padding};
use crate::system::{EventBus, Id as CoreId, TooltipBehavior, TooltipTarget};
use crate::themes::{
    Theme, THEME_BORDER, THEME_BORDER_FOCUS,
    THEME_PRIMARY,
};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, RenderBuffer, SetValue, SizeConstraint, SizeHint,
    ThemeBinding, Themed, UiAction, UiRawEvent,
};

const INVALID_INPUT_BG: Color = Color::Rgb(96, 0, 0);

#[derive(Clone, Debug)]
pub struct InputState {
    pub text: String,
    pub placeholder: String,
    pub text_style: Style,
    pub placeholder_style: Style,
    pub cursor_style: Style,
    pub padding: Padding,
}

#[derive(Clone, Debug)]
pub struct Input<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: InputState,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    hovered: bool,
    cursor_position: usize,
    theme_binding: ThemeBinding,
    input_pattern: Option<String>,
    input_regex: Option<Regex>,
    validation_pattern: Option<String>,
    validation_regex: Option<Regex>,
    invalid: bool,
    tooltip: TooltipBehavior,
}

impl<Id: Clone + Eq + Hash + 'static> Input<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: InputState {
                text: String::new(),
                placeholder: String::new(),
                text_style: Style::default(),
                placeholder_style: Style::default().fg(Color::DarkGray),
                cursor_style: Style::default().add_modifier(Modifier::REVERSED),
                padding: Padding::default(),
            },
            chrome: ControlChrome::from_style(BorderStyle::from_preset(BorderPreset::Rounded))
                .with_theme_prefix("system.input.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            hovered: false,
            cursor_position: 0,
            theme_binding: ThemeBinding::default(),
            input_pattern: None,
            input_regex: None,
            validation_pattern: None,
            validation_regex: None,
            invalid: false,
            tooltip: TooltipBehavior::default(),
        }
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme.clone());
        self.apply_theme_to_self(&theme);
        self
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.chrome.border_mut().set_title(title);
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        self.cursor_position = text.chars().count();
        self.state.text = text;
        self.invalid = self.is_invalid_value();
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

    pub fn with_regex(mut self, pattern: impl Into<String>) -> Result<Self, regex::Error> {
        self.set_input_regex(pattern)?;
        Ok(self)
    }

    pub fn set_regex(&mut self, pattern: impl Into<String>) -> Result<(), regex::Error> {
        self.set_input_regex(pattern)
    }

    pub fn with_input_regex(mut self, pattern: impl Into<String>) -> Result<Self, regex::Error> {
        self.set_input_regex(pattern)?;
        Ok(self)
    }

    pub fn set_input_regex(&mut self, pattern: impl Into<String>) -> Result<(), regex::Error> {
        let pattern = pattern.into();
        let compiled = Regex::new(&format!("^(?:{pattern})$"))?;
        self.input_pattern = Some(pattern.clone());
        self.input_regex = Some(compiled);
        if self.validation_regex.is_none() {
            self.validation_pattern = Some(pattern);
            self.validation_regex = self.input_regex.clone();
        }
        self.invalid = self.is_invalid_value();
        Ok(())
    }

    pub fn with_validation_regex(
        mut self,
        pattern: impl Into<String>,
    ) -> Result<Self, regex::Error> {
        self.set_validation_regex(pattern)?;
        Ok(self)
    }

    pub fn set_validation_regex(&mut self, pattern: impl Into<String>) -> Result<(), regex::Error> {
        let pattern = pattern.into();
        let compiled = Regex::new(&format!("^(?:{pattern})$"))?;
        self.validation_pattern = Some(pattern);
        self.validation_regex = Some(compiled);
        self.invalid = self.is_invalid_value();
        Ok(())
    }

    pub fn tooltip_at(&self, area: Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        self.tooltip.target_at(self.id.clone(), area, column, row)
    }

    pub fn set_text(&mut self, text: impl Into<String>)
    where
        Id: Into<CoreId>,
    {
        let text = text.into();
        if !self.is_allowed_text(&text) {
            return;
        }
        self.state.text = text;
        self.cursor_position = self.state.text.chars().count();
        self.invalid = self.is_invalid_value();
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.state.placeholder = placeholder.into();
        self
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

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
        self
    }

    pub fn with_text_style(mut self, style: Style) -> Self {
        self.state.text_style = style;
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

    fn insert_char(&mut self, ch: char)
    where
        Id: Into<CoreId>,
    {
        let byte_index = char_index_to_byte_index(&self.state.text, self.cursor_position);
        let mut candidate = self.state.text.clone();
        candidate.insert(byte_index, ch);
        if !self.is_allowed_text(&candidate) {
            return;
        }
        self.state.text = candidate;
        self.cursor_position = self.cursor_position.saturating_add(1);
        self.invalid = self.is_invalid_value();
    }

    fn backspace(&mut self)
    where
        Id: Into<CoreId>,
    {
        if self.cursor_position == 0 {
            return;
        }
        let end = char_index_to_byte_index(&self.state.text, self.cursor_position);
        let start = char_index_to_byte_index(&self.state.text, self.cursor_position.saturating_sub(1));
        let mut candidate = self.state.text.clone();
        candidate.replace_range(start..end, "");
        if !self.is_allowed_text(&candidate) {
            return;
        }
        self.state.text = candidate;
        self.cursor_position = self.cursor_position.saturating_sub(1);
        self.invalid = self.is_invalid_value();
    }

    fn delete(&mut self)
    where
        Id: Into<CoreId>,
    {
        let len = self.state.text.chars().count();
        if self.cursor_position >= len {
            return;
        }
        let start = char_index_to_byte_index(&self.state.text, self.cursor_position);
        let end = char_index_to_byte_index(&self.state.text, self.cursor_position.saturating_add(1));
        let mut candidate = self.state.text.clone();
        candidate.replace_range(start..end, "");
        if !self.is_allowed_text(&candidate) {
            return;
        }
        self.state.text = candidate;
        self.invalid = self.is_invalid_value();
    }

    fn emit_change(&mut self, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        bus.publish(UiAction::InputChanged {
            id: self.id.clone().into(),
            text: self.state.text.clone(),
        });
    }

    fn apply_theme_to_self(&mut self, theme: &Theme) {
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_style(Style::default().fg(theme.fgbg_or_default(THEME_BORDER).fg))
                .with_theme(theme),
        );
        self.chrome.set_focused_border_style(
            Style::default().fg(theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
        );
        self.chrome.set_hovered_border_style(
            Style::default().fg(theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
        );
        let input_fg = theme.color_or_default("system.input.default.fg", Color::White);
        let input_bg = theme.color_or_default("system.input.default.bg", Color::Black);
        let primary = theme.fgbg_or_default(THEME_PRIMARY);
        self.state.text_style = Style::default().fg(input_fg).bg(input_bg);
        self.state.placeholder_style = Style::default().fg(Color::DarkGray).bg(input_bg);
        self.state.cursor_style = Style::default()
            .fg(primary.fg)
            .bg(primary.bg)
            .add_modifier(Modifier::REVERSED);
    }

    fn is_allowed_text(&self, text: &str) -> bool {
        self.input_regex
            .as_ref()
            .map(|regex| text.is_empty() || regex.is_match(text))
            .unwrap_or(true)
    }

    fn is_invalid_value(&self) -> bool {
        self.validation_regex
            .as_ref()
            .map(|regex| !self.state.text.is_empty() && !regex.is_match(&self.state.text))
            .unwrap_or(false)
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for Input<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for Input<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(&theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for Input<Id> {
    fn set_focused(&mut self, focused: bool) {
        if self.focused && !focused {
            self.invalid = self.is_invalid_value();
        }
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> HandleEvent for Input<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        match event {
            UiRawEvent::MouseMove { column, row } => {
                self.hovered = point_in_rect(column, row, area);
                EventResult::Bubble
            }
            UiRawEvent::MouseDown { column, row } => {
                if !point_in_rect(column, row, area) {
                    return EventResult::Bubble;
                }
                self.focused = true;
                if let Some(content) = input_content_area(area, self.chrome.border(), &self.state.padding) {
                    let relative = column.saturating_sub(content.x) as usize;
                    let text_len = self.state.text.chars().count();
                    self.cursor_position = relative.min(text_len);
                }
                EventResult::Handled
            }
            UiRawEvent::Activate => {
                if self.focused {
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
                    KeyCode::Left => {
                        self.cursor_position = self.cursor_position.saturating_sub(1);
                        EventResult::Handled
                    }
                    KeyCode::Right => {
                        self.cursor_position =
                            (self.cursor_position + 1).min(self.state.text.chars().count());
                        EventResult::Handled
                    }
                    KeyCode::Home => {
                        self.cursor_position = 0;
                        EventResult::Handled
                    }
                    KeyCode::End => {
                        self.cursor_position = self.state.text.chars().count();
                        EventResult::Handled
                    }
                    KeyCode::Backspace => {
                        self.backspace();
                        self.emit_change(bus);
                        EventResult::Handled
                    }
                    KeyCode::Delete => {
                        self.delete();
                        self.emit_change(bus);
                        EventResult::Handled
                    }
                    KeyCode::Char(ch)
                        if !key.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                    {
                        self.insert_char(ch);
                        self.emit_change(bus);
                        EventResult::Handled
                    }
                    _ => EventResult::Bubble,
                }
            }
            _ => EventResult::Bubble,
        }
    }

}

impl<Id: Clone + Eq + Hash + 'static> Render for Input<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        self.render_buffer_with_context(area, frame.buffer_mut(), ctx);
    }
}

impl<Id: Clone + Eq + Hash + 'static> RenderBuffer for Input<Id> {
    fn render_buffer_with_context(&self, area: Rect, buf: &mut Buffer, ctx: &ComponentContext) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(&resolved_theme);

        let outer = inset_rect(area, resolved.state.padding.margin);
        if outer.width == 0 || outer.height == 0 {
            return;
        }

        let border = if resolved.focused || resolved.hovered {
            resolved.chrome.resolved_visual(&resolved_theme, true, true)
        } else {
            resolved
                .chrome
                .resolved_visual(&resolved_theme, resolved.focused, resolved.hovered)
        }
        .with_title(resolved.chrome.border().title_text().unwrap_or(""));

        let Some(content_area) = border.render_buffer(buf, outer) else {
            return;
        };
        let inner = inset_rect(content_area, resolved.state.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }

        let (text, style) = if resolved.state.text.is_empty() {
            (resolved.state.placeholder.clone(), resolved.state.placeholder_style)
        } else {
            let text_style = if !resolved.focused && resolved.invalid {
                resolved.state.text_style.bg(INVALID_INPUT_BG)
            } else {
                resolved.state.text_style
            };
            (resolved.state.text.clone(), text_style)
        };

        let line = input_line(
            &text,
            style,
            resolved.focused,
            resolved.cursor_position,
            resolved.state.cursor_style,
            inner.width as usize,
        );
        Paragraph::new(line).render(inner, buf);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for Input<Id> {
    fn size_hint(&self) -> SizeHint {
        let theme = self.theme_binding.resolve(&Theme::default());
        let border = self.chrome.resolved_visual(&theme, false, false);
        let content_width = self
            .state
            .text
            .chars()
            .count()
            .max(self.state.placeholder.chars().count())
            .min(u16::MAX as usize) as u16;
        let preferred_width = content_width
            .saturating_add(self.state.padding.padding.left)
            .saturating_add(self.state.padding.padding.right)
            .saturating_add(self.state.padding.margin.left)
            .saturating_add(self.state.padding.margin.right)
            .max(8);
        let preferred_height = 1u16
            .saturating_add(self.state.padding.padding.top)
            .saturating_add(self.state.padding.padding.bottom)
            .saturating_add(self.state.padding.margin.top)
            .saturating_add(self.state.padding.margin.bottom);

        let mut preferred = ComponentSize::new(preferred_width, preferred_height);
        if border.has_border() {
            preferred.width = preferred.width.saturating_add(2);
            preferred.height = preferred.height.saturating_add(2);
        }
        preferred = self.size_constraint.apply_to(preferred);

        let mut min = ComponentSize::new(8, 1);
        if border.has_border() {
            min.width = min.width.saturating_add(2);
            min.height = min.height.saturating_add(2);
        }
        min = self.size_constraint.apply_to(min);

        SizeHint::new(min, preferred, None)
    }

}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> SetValue for Input<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        let ComponentValue::Text(text) = value else {
            return false;
        };
        if !self.is_allowed_text(&text) {
            return false;
        }
        self.state.text = text;
        self.cursor_position = self.state.text.chars().count();
        self.invalid = self.is_invalid_value();
        true
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for Input<Id> {
    fn value(&self) -> ComponentValue {
        ComponentValue::Text(self.state.text.clone())
    }
}

fn input_content_area<Id: Clone + Eq + Hash + 'static>(
    area: Rect,
    border: &ComponentBorder<Id>,
    padding: &Padding,
) -> Option<Rect> {
    let outer = inset_rect(area, padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return None;
    }
    Some(inset_rect(border.content_area(outer, border.visual())?, padding.padding))
}

fn input_line(
    text: &str,
    text_style: Style,
    show_cursor: bool,
    cursor_position: usize,
    cursor_style: Style,
    width: usize,
) -> Line<'static> {
    if width == 0 {
        return Line::default();
    }
    let chars: Vec<char> = text.chars().collect();
    let visible_start = if show_cursor && cursor_position >= width {
        cursor_position.saturating_sub(width.saturating_sub(1))
    } else {
        0
    };
    let visible_end = (visible_start + width).min(chars.len());
    let mut spans = Vec::new();
    let visible: Vec<char> = chars[visible_start..visible_end].to_vec();
    let cursor_visible = show_cursor
        && cursor_position >= visible_start
        && cursor_position <= visible_end;

    if !cursor_visible {
        let text: String = visible.iter().collect();
        spans.push(Span::styled(format!("{text:<width$}"), text_style));
        return Line::from(spans);
    }

    let cursor_local = cursor_position.saturating_sub(visible_start).min(width);
    let before: String = visible.iter().take(cursor_local).collect();
    if !before.is_empty() {
        spans.push(Span::styled(before, text_style));
    }

    let cursor_char = visible
        .get(cursor_local)
        .copied()
        .unwrap_or(' ');
    spans.push(Span::styled(cursor_char.to_string(), cursor_style));

    let after_start = cursor_local.saturating_add(usize::from(cursor_local < visible.len()));
    let after: String = visible.iter().skip(after_start).collect();
    let used = visible.len().max(cursor_local.saturating_add(1));
    if !after.is_empty() {
        spans.push(Span::styled(after, text_style));
    }
    if used < width {
        spans.push(Span::styled(" ".repeat(width - used), text_style));
    }

    Line::from(spans)
}

fn char_index_to_byte_index(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(index, _)| index)
        .unwrap_or(text.len())
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

