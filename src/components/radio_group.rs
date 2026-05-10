use std::hash::Hash;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::components::border::{BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::system::{EventBus, Id as CoreId};
use crate::text::screen_width;
use crate::themes::{
    THEME_BORDER, THEME_BORDER_FOCUS, THEME_FOCUS_MODIFIERS, THEME_NORMAL, THEME_PRIMARY,
    THEME_PRIMARY_FOCUS, THEME_SECONDARY, THEME_SECONDARY_FOCUS, Theme, ThemeScope,
};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, SetValue, SizeConstraint, ThemeBinding, Themed, UiAction,
    UiRawEvent,
};

const DEFAULT_RADIO_SELECTED: &str = "\u{26AA}";
const DEFAULT_RADIO_UNSELECTED: &str = "\u{26AB}";
const FLOW_GAP: u16 = 2;
const LABEL_GAP: u16 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RadioGroupLayout {
    Flow,
    Vertical,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RadioItem {
    pub item_id: String,
    pub label: String,
}

impl RadioItem {
    pub fn new(item_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            item_id: item_id.into(),
            label: label.into(),
        }
    }
}

#[derive(Clone, Debug)]
struct RadioGroupState {
    items: Vec<RadioItem>,
    selected: Option<usize>,
    focused_index: Option<usize>,
    hovered: Option<usize>,
    layout: RadioGroupLayout,
}

#[derive(Clone, Debug)]
pub struct RadioGroup<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: RadioGroupState,
    theme_scope: ThemeScope,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    disabled: bool,
    theme_binding: ThemeBinding,
}

fn style_from_fgbg(colors: crate::themes::FgBg) -> Style {
    Style::default().fg(colors.fg).bg(colors.bg)
}

impl<Id: Clone + Eq + Hash + 'static> RadioGroup<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: RadioGroupState {
                items: Vec::new(),
                selected: None,
                focused_index: None,
                hovered: None,
                layout: RadioGroupLayout::Flow,
            },
            theme_scope: ThemeScope::new("system.radio"),
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.radio.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            disabled: false,
            theme_binding: ThemeBinding::default(),
        }
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme.clone());
        self.apply_theme_to_self(theme);
        self
    }

    pub fn with_items(mut self, items: Vec<RadioItem>) -> Self {
        self.state.items = items;
        self.clamp_selected();
        self
    }

    pub fn add_item(mut self, item_id: impl Into<String>, label: impl Into<String>) -> Self {
        self.state.items.push(RadioItem::new(item_id, label));
        self
    }

    pub fn with_layout_mode(mut self, layout: RadioGroupLayout) -> Self {
        self.state.layout = layout;
        self
    }

    pub fn with_selected(mut self, selected: Option<usize>) -> Self {
        self.state.selected = selected;
        self.clamp_selected();
        if self.state.focused_index.is_none() {
            self.state.focused_index = self.state.selected;
        }
        self
    }

    pub fn with_selected_item_id(mut self, item_id: impl AsRef<str>) -> Self {
        self.state.selected = self
            .state
            .items
            .iter()
            .position(|item| item.item_id == item_id.as_ref());
        if self.state.focused_index.is_none() {
            self.state.focused_index = self.state.selected;
        }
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

    pub fn with_selected_glyph(mut self, glyph: impl Into<String>) -> Self {
        self.theme_scope.set(
            "glyph.selected.glyph",
            crate::themes::ThemeValue::Text(glyph.into()),
        );
        self
    }

    pub fn with_unselected_glyph(mut self, glyph: impl Into<String>) -> Self {
        self.theme_scope.set(
            "glyph.default.glyph",
            crate::themes::ThemeValue::Text(glyph.into()),
        );
        self
    }

    pub fn with_selected_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("glyph.selected", style);
        self
    }

    pub fn with_unselected_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("glyph.default", style);
        self
    }

    pub fn with_selected_focus_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("glyph.selected.focus", style);
        self
    }

    pub fn with_unselected_focus_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("glyph.focus", style);
        self
    }

    pub fn with_selected_disabled_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("glyph.selected.disabled", style);
        self
    }

    pub fn with_unselected_disabled_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("glyph.disabled", style);
        self
    }

    pub fn with_text_style(mut self, style: Style) -> Self {
        self.theme_scope.set_style("label.default", style);
        self
    }

    pub fn with_focus_modifiers(mut self, modifiers: Modifier) -> Self {
        self.theme_scope.set(
            "label.focus.modifier",
            crate::themes::ThemeValue::Modifier(modifiers),
        );
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self.state.hovered = None;
        self
    }

    pub fn with_height(mut self, height: u16) -> Self {
        self.size_constraint = self.size_constraint.with_height(height);
        self
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.state.selected
    }

    pub fn selected_item(&self) -> Option<&RadioItem> {
        self.state
            .selected
            .and_then(|index| self.state.items.get(index))
    }

    fn clamp_selected(&mut self) {
        if let Some(selected) = self.state.selected
            && selected >= self.state.items.len()
        {
            self.state.selected = self.state.items.len().checked_sub(1);
        }
        if let Some(focused_index) = self.state.focused_index
            && focused_index >= self.state.items.len()
        {
            self.state.focused_index = self.state.items.len().checked_sub(1);
        }
        if self.state.focused_index.is_none() && !self.state.items.is_empty() {
            self.state.focused_index = self.state.selected.or(Some(0));
        }
    }

    fn content_area(&self, area: Rect) -> Option<Rect> {
        self.chrome
            .border()
            .content_area(area, self.chrome.visual())
    }

    fn item_text_width(&self, item: &RadioItem, selected: bool) -> u16 {
        let glyph = if selected {
            self.theme_scope.text_or(
                &Theme::default(),
                "glyph.selected.glyph",
                DEFAULT_RADIO_SELECTED,
            )
        } else {
            self.theme_scope.text_or(
                &Theme::default(),
                "glyph.default.glyph",
                DEFAULT_RADIO_UNSELECTED,
            )
        };
        (screen_width(&glyph) + LABEL_GAP as usize + screen_width(&item.label))
            .min(u16::MAX as usize) as u16
    }

    fn item_rects(&self, area: Rect) -> Vec<Rect> {
        let Some(content) = self.content_area(area) else {
            return Vec::new();
        };
        let mut rects = Vec::with_capacity(self.state.items.len());
        match self.state.layout {
            RadioGroupLayout::Flow => {
                let mut x = content.x;
                for (index, item) in self.state.items.iter().enumerate() {
                    if x >= content.x.saturating_add(content.width) {
                        break;
                    }
                    let item_width = self
                        .item_text_width(item, self.state.selected == Some(index))
                        .min(content.x.saturating_add(content.width).saturating_sub(x));
                    rects.push(Rect::new(x, content.y, item_width.max(1), 1));
                    x = x.saturating_add(item_width).saturating_add(FLOW_GAP);
                }
            }
            RadioGroupLayout::Vertical => {
                let mut y = content.y;
                for (index, item) in self.state.items.iter().enumerate() {
                    if y >= content.y.saturating_add(content.height) {
                        break;
                    }
                    let item_width = self
                        .item_text_width(item, self.state.selected == Some(index))
                        .min(content.width)
                        .max(1);
                    rects.push(Rect::new(content.x, y, item_width, 1));
                    y = y.saturating_add(1);
                }
            }
        }
        rects
    }

    fn item_index_at(&self, area: Rect, column: u16, row: u16) -> Option<usize> {
        self.item_rects(area)
            .iter()
            .position(|rect| point_in_rect(column, row, *rect))
    }

    fn set_selected_index(&mut self, index: usize) -> bool {
        if index >= self.state.items.len() || self.state.selected == Some(index) {
            return false;
        }
        self.state.selected = Some(index);
        true
    }

    fn set_focused_index(&mut self, index: usize) -> bool {
        if index >= self.state.items.len() || self.state.focused_index == Some(index) {
            return false;
        }
        self.state.focused_index = Some(index);
        true
    }

    fn move_focus(&mut self, delta: isize) -> bool {
        if self.state.items.is_empty() {
            return false;
        }
        let current = self.state.focused_index.unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, self.state.items.len().saturating_sub(1) as isize);
        self.set_focused_index(next as usize)
    }

    fn select_focused(&mut self) -> bool {
        let Some(index) = self.state.focused_index else {
            return false;
        };
        self.set_selected_index(index)
    }

    fn emit_changed(&self, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        let Some(index) = self.state.selected else {
            return;
        };
        let Some(item) = self.state.items.get(index) else {
            return;
        };
        bus.publish(UiAction::RadioChanged {
            id: self.id.clone().into(),
            selected_index: index,
            item_id: item.item_id.clone(),
            item_label: item.label.clone(),
        });
    }

    fn apply_theme_to_self(&mut self, theme: Theme) {
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_style(style_from_fgbg(theme.fgbg_or_default(THEME_BORDER))),
        );
        self.chrome
            .set_focused_border_style(style_from_fgbg(theme.fgbg_or_default(THEME_BORDER_FOCUS)));
        if !self.theme_scope.has("label.default.fg") {
            self.theme_scope.set_style(
                "label.default",
                style_from_fgbg(theme.fgbg_or_default(THEME_NORMAL)),
            );
        }
        if !self.theme_scope.has("glyph.selected.glyph") {
            self.theme_scope.set(
                "glyph.selected.glyph",
                crate::themes::ThemeValue::Text(self.theme_scope.text_or(
                    &theme,
                    "glyph.selected.glyph",
                    DEFAULT_RADIO_SELECTED,
                )),
            );
        }
        if !self.theme_scope.has("glyph.default.glyph") {
            self.theme_scope.set(
                "glyph.default.glyph",
                crate::themes::ThemeValue::Text(self.theme_scope.text_or(
                    &theme,
                    "glyph.default.glyph",
                    DEFAULT_RADIO_UNSELECTED,
                )),
            );
        }
        if !self.theme_scope.has("glyph.selected.fg") {
            self.theme_scope.set_style(
                "glyph.selected",
                self.theme_scope.style_or(
                    &theme,
                    "glyph.selected",
                    style_from_fgbg(theme.fgbg_or_default(THEME_PRIMARY)),
                ),
            );
        }
        if !self.theme_scope.has("glyph.default.fg") {
            self.theme_scope.set_style(
                "glyph.default",
                self.theme_scope.style_or(
                    &theme,
                    "glyph.default",
                    style_from_fgbg(theme.fgbg_or_default(THEME_SECONDARY)),
                ),
            );
        }
        if !self.theme_scope.has("glyph.selected.focus.fg") {
            self.theme_scope.set_style(
                "glyph.selected.focus",
                self.theme_scope.style_or(
                    &theme,
                    "glyph.selected.focus",
                    style_from_fgbg(theme.fgbg_or_default(THEME_PRIMARY_FOCUS)),
                ),
            );
        }
        if !self.theme_scope.has("glyph.focus.fg") {
            self.theme_scope.set_style(
                "glyph.focus",
                self.theme_scope.style_or(
                    &theme,
                    "glyph.focus",
                    style_from_fgbg(theme.fgbg_or_default(THEME_SECONDARY_FOCUS)),
                ),
            );
        }
        if !self.theme_scope.has("glyph.selected.disabled.fg") {
            self.theme_scope.set_style(
                "glyph.selected.disabled",
                self.theme_scope.style_or(
                    &theme,
                    "glyph.selected.disabled",
                    style_from_fgbg(theme.fgbg_or_default("system.button.disabled")),
                ),
            );
        }
        if !self.theme_scope.has("glyph.disabled.fg") {
            self.theme_scope.set_style(
                "glyph.disabled",
                self.theme_scope.style_or(
                    &theme,
                    "glyph.disabled",
                    style_from_fgbg(theme.fgbg_or_default("system.button.disabled")),
                ),
            );
        }
        if !self.theme_scope.has("label.focus.modifier") {
            self.theme_scope.set(
                "label.focus.modifier",
                crate::themes::ThemeValue::Modifier(
                    theme.modifier_or_default(THEME_FOCUS_MODIFIERS),
                ),
            );
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for RadioGroup<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for RadioGroup<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn focus_first(&mut self) {
        self.focused = true;
        if !self.state.items.is_empty() {
            self.state.focused_index = Some(0);
        }
    }

    fn focus_last(&mut self) {
        self.focused = true;
        if !self.state.items.is_empty() {
            self.state.focused_index = Some(self.state.items.len().saturating_sub(1));
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for RadioGroup<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> HandleEvent for RadioGroup<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        match event {
            UiRawEvent::KeyPress(key) => {
                if !self.focused || self.disabled {
                    return EventResult::Bubble;
                }
                let changed = match key.code {
                    KeyCode::Left | KeyCode::Up => self.move_focus(-1),
                    KeyCode::Right | KeyCode::Down => self.move_focus(1),
                    KeyCode::Enter | KeyCode::Char(' ') => self.select_focused(),
                    _ => false,
                };
                if changed {
                    if matches!(key.code, KeyCode::Enter | KeyCode::Char(' ')) {
                        self.emit_changed(bus);
                    }
                    EventResult::Handled
                } else {
                    if matches!(
                        key.code,
                        KeyCode::Left | KeyCode::Up | KeyCode::Right | KeyCode::Down
                    ) {
                        EventResult::Handled
                    } else {
                        EventResult::Bubble
                    }
                }
            }
            UiRawEvent::Activate => {
                if !self.focused || self.disabled || self.state.items.is_empty() {
                    return EventResult::Bubble;
                }
                if self.state.focused_index.is_none() {
                    self.state.focused_index = Some(0);
                }
                self.select_focused();
                self.emit_changed(bus);
                EventResult::Handled
            }
            UiRawEvent::MouseMove { column, row } => {
                if self.disabled {
                    self.state.hovered = None;
                    return EventResult::Bubble;
                }
                self.state.hovered = self.item_index_at(area, column, row);
                if self.state.hovered.is_some() {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                if self.disabled {
                    return EventResult::Bubble;
                }
                let Some(index) = self.item_index_at(area, column, row) else {
                    return EventResult::Bubble;
                };
                self.state.focused_index = Some(index);
                if self.set_selected_index(index) {
                    self.emit_changed(bus);
                }
                EventResult::Handled
            }
            _ => EventResult::Bubble,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for RadioGroup<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let theme = self.theme_binding.resolve(&ctx.theme);
        let border = self.chrome.resolved_visual(&theme, self.focused, false);
        let Some(_content) = self.chrome.border().content_area(area, &border) else {
            return;
        };
        let _ = border.render(frame, area);

        let Some(_content) = self.content_area(area) else {
            return;
        };
        let rects = self.item_rects(area);
        let buf = frame.buffer_mut();
        for (index, item) in self.state.items.iter().enumerate() {
            let Some(rect) = rects.get(index).copied() else {
                break;
            };
            let selected = self.state.selected == Some(index);
            let item_focused = self.focused && self.state.focused_index == Some(index);
            let hovered = self.state.hovered == Some(index);
            let glyph = if selected {
                self.theme_scope
                    .text_or(&theme, "glyph.selected.glyph", DEFAULT_RADIO_SELECTED)
            } else {
                self.theme_scope
                    .text_or(&theme, "glyph.default.glyph", DEFAULT_RADIO_UNSELECTED)
            };
            let glyph_style = if self.disabled {
                if selected {
                    self.theme_scope
                        .style_or(&theme, "glyph.selected.disabled", Style::default())
                } else {
                    self.theme_scope
                        .style_or(&theme, "glyph.disabled", Style::default())
                }
            } else if item_focused || hovered {
                if selected {
                    self.theme_scope
                        .style_or(&theme, "glyph.selected.focus", Style::default())
                } else {
                    self.theme_scope
                        .style_or(&theme, "glyph.focus", Style::default())
                }
            } else if selected {
                self.theme_scope
                    .style_or(&theme, "glyph.selected", Style::default())
            } else {
                self.theme_scope
                    .style_or(&theme, "glyph.default", Style::default())
            };
            let mut text_style =
                self.theme_scope
                    .style_or(&theme, "label.default", Style::default());
            if item_focused && !self.disabled {
                text_style = text_style.add_modifier(self.theme_scope.modifier_or(
                    &theme,
                    "label.focus.modifier",
                    Modifier::empty(),
                ));
            }

            buf.set_stringn(rect.x, rect.y, &glyph, rect.width as usize, glyph_style);
            let glyph_width = screen_width(&glyph).min(u16::MAX as usize) as u16;
            if rect.width > glyph_width {
                buf.set_stringn(
                    rect.x.saturating_add(glyph_width),
                    rect.y,
                    " ",
                    LABEL_GAP as usize,
                    text_style,
                );
            }
            if rect.width > glyph_width.saturating_add(LABEL_GAP) {
                buf.set_stringn(
                    rect.x.saturating_add(glyph_width).saturating_add(LABEL_GAP),
                    rect.y,
                    &item.label,
                    rect.width
                        .saturating_sub(glyph_width)
                        .saturating_sub(LABEL_GAP) as usize,
                    text_style,
                );
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for RadioGroup<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            let (mut width, mut height) = match self.state.layout {
                RadioGroupLayout::Flow => {
                    let mut width = 0u16;
                    for (index, item) in self.state.items.iter().enumerate() {
                        width = width.saturating_add(
                            self.item_text_width(item, self.state.selected == Some(index)),
                        );
                        if index + 1 < self.state.items.len() {
                            width = width.saturating_add(FLOW_GAP);
                        }
                    }
                    (width.max(1), 1)
                }
                RadioGroupLayout::Vertical => {
                    let width = self
                        .state
                        .items
                        .iter()
                        .enumerate()
                        .map(|(index, item)| {
                            self.item_text_width(item, self.state.selected == Some(index))
                        })
                        .max()
                        .unwrap_or(1);
                    (width.max(1), self.state.items.len().max(1) as u16)
                }
            };

            let border = self.chrome.visual();
            width = width.saturating_add(border.width_overhead());
            height = height.saturating_add(border.height_overhead());

            self.size_constraint
                .apply_to(ComponentSize::new(width.max(1), height.max(1)))
        })
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> SetValue for RadioGroup<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        match value {
            ComponentValue::Numeric(index) => {
                if index < 0 {
                    return false;
                }
                self.set_selected_index(index as usize)
            }
            ComponentValue::Text(item_id) => {
                let Some(index) = self
                    .state
                    .items
                    .iter()
                    .position(|item| item.item_id == item_id)
                else {
                    return false;
                };
                self.set_selected_index(index)
            }
            _ => false,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for RadioGroup<Id> {
    fn value(&self) -> ComponentValue {
        self.selected_item()
            .map(|item| ComponentValue::Text(item.item_id.clone()))
            .unwrap_or_else(|| ComponentValue::Text(String::new()))
    }
}

fn point_in_rect(column: u16, row: u16, rect: Rect) -> bool {
    column >= rect.x
        && column < rect.x.saturating_add(rect.width)
        && row >= rect.y
        && row < rect.y.saturating_add(rect.height)
}
