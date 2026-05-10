use std::collections::HashSet;
use std::hash::Hash;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::components::border::{
    BorderPropagation, BorderStyle, BorderType, ComponentBorder, ControlChrome,
};
use crate::components::padding::{Padding, inset_rect};
use crate::components::popup_list::{
    PopupListRenderInfo, PopupListStyle, draw_popup_list, measure_popup_list, point_inside_popup,
    popup_index_from_point,
};
use crate::components::select_box::{
    KeyValueModel, SelectDataModel, SelectRenderInfo, SelectWidthMode,
};
use crate::system::{EventBus, Id as CoreId, TooltipBehavior, TooltipTarget};
use crate::text::{clip_to_width, screen_width};
use crate::themes::{
    THEME_BORDER, THEME_BORDER_FOCUS, THEME_BORDER_TYPE, THEME_NORMAL, THEME_PRIMARY, Theme,
};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, SetValue, SizeConstraint, ThemeBinding, Themed, UiAction,
    UiActionPayload, UiComponentEvent, UiComponentType, UiRawEvent,
};

const DEFAULT_CHECKED_GLYPH: &str = "\u{2714} ";
const DEFAULT_UNCHECKED_GLYPH: &str = "[]";

#[derive(Clone, Debug)]
pub struct SelectMultipleState {
    pub highlighted_index: usize,
    pub is_open: bool,
    pub scroll: usize,
    pub placeholder: String,
    pub text_style: Style,
    pub chevron_style: Style,
    pub closed_chevron: Option<String>,
    pub show_unfocused_chevron: bool,
    pub highlight_style: Style,
    pub checked_glyph: String,
    pub unchecked_glyph: String,
    pub check_style: Style,
    pub max_dropdown_rows: usize,
    pub width_mode: SelectWidthMode,
    pub control_width: Option<u16>,
    pub padding: Padding,
}

impl Default for SelectMultipleState {
    fn default() -> Self {
        Self {
            highlighted_index: 0,
            is_open: false,
            scroll: 0,
            placeholder: "Select...".to_string(),
            text_style: Style::default(),
            chevron_style: Style::default().fg(Color::LightCyan),
            closed_chevron: Some("\u{25BC}".to_string()),
            show_unfocused_chevron: true,
            highlight_style: Style::default().add_modifier(Modifier::REVERSED),
            checked_glyph: DEFAULT_CHECKED_GLYPH.to_string(),
            unchecked_glyph: DEFAULT_UNCHECKED_GLYPH.to_string(),
            check_style: Style::default(),
            max_dropdown_rows: 8,
            width_mode: SelectWidthMode::FitContent,
            control_width: None,
            padding: Padding::default(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SelectMultiple<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    model: KeyValueModel,
    selected_keys: HashSet<String>,
    state: SelectMultipleState,
    chrome: ControlChrome<Id>,
    overlay_border: ComponentBorder<()>,
    size_constraint: SizeConstraint,
    focused: bool,
    hovered: bool,
    theme_binding: ThemeBinding,
    show_border_override: bool,
    overlay_border_override: bool,
    border_kind_override: bool,
    tooltip: TooltipBehavior,
}

impl<Id: Clone + Eq + Hash + 'static> SelectMultiple<Id> {
    pub fn new(id: Id, model: KeyValueModel) -> Self {
        Self {
            id,
            model,
            selected_keys: HashSet::new(),
            state: SelectMultipleState::default(),
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.select.border"),
            overlay_border: ComponentBorder::from_style(BorderStyle::new()),
            size_constraint: SizeConstraint::default(),
            focused: false,
            hovered: false,
            theme_binding: ThemeBinding::default(),
            show_border_override: false,
            overlay_border_override: false,
            border_kind_override: false,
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

    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.state.placeholder = placeholder.into();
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

    pub fn with_show_border(mut self, show_border: bool) -> Self {
        self.chrome.set_border_type(if show_border {
            self.chrome.visual().border_type()
        } else {
            BorderType::None
        });
        self.show_border_override = true;
        self
    }

    pub fn with_show_overlay_border(mut self, show_overlay_border: bool) -> Self {
        self.overlay_border
            .set_visual(self.overlay_border.visual().clone().with_border_type(
                if show_overlay_border {
                    self.overlay_border.visual().border_type()
                } else {
                    BorderType::None
                },
            ));
        self.overlay_border_override = true;
        self
    }

    pub fn with_no_border(self) -> Self {
        self.with_border_type(BorderType::None, BorderPropagation::Local)
    }

    pub fn with_border_type(self, border_type: BorderType, propagation: BorderPropagation) -> Self {
        if matches!(propagation, BorderPropagation::OnlyInherited) {
            self
        } else {
            let mut this = self;
            this.show_border_override = true;
            this.border_kind_override = true;
            this.chrome.set_border_type(border_type);
            this
        }
    }

    pub fn with_overlay_border_type(
        self,
        border_type: BorderType,
        propagation: BorderPropagation,
    ) -> Self {
        if matches!(propagation, BorderPropagation::OnlyInherited) {
            self
        } else {
            let mut this = self;
            this.overlay_border.set_visual(
                this.overlay_border
                    .visual()
                    .clone()
                    .with_border_type(border_type),
            );
            this.overlay_border_override = true;
            this
        }
    }

    pub fn with_width_mode(mut self, width_mode: SelectWidthMode) -> Self {
        self.state.width_mode = width_mode;
        self
    }

    pub fn with_control_width(mut self, control_width: Option<u16>) -> Self {
        self.state.control_width = control_width;
        self
    }

    pub fn tooltip_at(&self, area: Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        self.tooltip.target_at(self.id.clone(), area, column, row)
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
        self
    }

    pub fn with_max_dropdown_rows(mut self, rows: usize) -> Self {
        self.state.max_dropdown_rows = rows.max(1);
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

    pub fn is_selected(&self, key: &str) -> bool {
        self.selected_keys.contains(key)
    }

    pub fn set_selected(&mut self, key: &str, selected: bool) -> bool
    where
        Id: Into<CoreId>,
    {
        let Some(index) = self.model.items.iter().position(|item| item.key == key) else {
            return false;
        };
        let mut ignored_bus = EventBus::new();
        self.set_selected_index(index, selected, &mut ignored_bus)
    }

    pub fn unset_selected(&mut self, key: &str) -> bool
    where
        Id: Into<CoreId>,
    {
        self.set_selected(key, false)
    }

    pub fn selected_values_text(&self) -> String {
        let values: Vec<&str> = self
            .model
            .items
            .iter()
            .filter(|item| self.selected_keys.contains(&item.key))
            .map(|item| item.value.as_str())
            .collect();
        if values.is_empty() {
            self.state.placeholder.clone()
        } else {
            values.join(", ")
        }
    }

    fn display_text(&self) -> String {
        self.selected_values_text()
    }

    fn max_row_width(&self) -> usize {
        self.model
            .items
            .iter()
            .map(|item| screen_width(&item.value).saturating_add(3))
            .max()
            .unwrap_or_else(|| screen_width(&self.state.placeholder).saturating_add(3))
    }

    fn desired_width(&self) -> u16 {
        let display_width = screen_width(&self.display_text());
        (self
            .max_row_width()
            .max(display_width)
            .max(screen_width(&self.state.placeholder))
            .saturating_add(4))
        .min(u16::MAX as usize) as u16
    }

    fn render_info(&self, area: Rect, frame_area: Rect) -> SelectRenderInfo {
        measure_select_multiple(
            area,
            &self.model,
            &self.state,
            self.chrome.visual(),
            &self.overlay_border,
            self.desired_width(),
            frame_area,
            self.chrome.border().title_text().unwrap_or(""),
        )
    }

    fn toggle_highlighted(&mut self, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        if self.model.items.is_empty() {
            return;
        }
        let index = self.state.highlighted_index.min(self.model.items.len() - 1);
        let selected = !self.is_index_selected(index);
        let _ = self.set_selected_index(index, selected, bus);
    }

    fn set_selected_index(&mut self, index: usize, selected: bool, bus: &mut EventBus) -> bool
    where
        Id: Into<CoreId>,
    {
        let Some(item) = self.model.items.get(index) else {
            return false;
        };
        let changed = if selected {
            self.selected_keys.insert(item.key.clone())
        } else {
            self.selected_keys.remove(&item.key)
        };
        if changed {
            bus.publish(UiAction::ComponentEvent {
                component: UiComponentType::Select,
                id: self.id.clone().into(),
                event: UiComponentEvent::Select,
                payload: UiActionPayload::default()
                    .with_key(item.key.clone())
                    .with_value(item.value.clone())
                    .with_selected(selected),
            });
        }
        changed
    }

    fn is_index_selected(&self, index: usize) -> bool {
        self.model
            .items
            .get(index)
            .map(|item| self.selected_keys.contains(&item.key))
            .unwrap_or(false)
    }

    fn clamp_state(&mut self) {
        let len = self.model.len();
        if len == 0 {
            self.state.highlighted_index = 0;
            self.state.scroll = 0;
            self.state.is_open = false;
            return;
        }
        self.state.highlighted_index = self.state.highlighted_index.min(len - 1);
        let max_scroll = len.saturating_sub(self.state.max_dropdown_rows.max(1));
        self.state.scroll = self.state.scroll.min(max_scroll);
    }

    fn ensure_visible(&mut self) {
        let len = self.model.len();
        if len == 0 {
            self.state.scroll = 0;
            return;
        }
        let window = self.state.max_dropdown_rows.max(1);
        if self.state.highlighted_index < self.state.scroll {
            self.state.scroll = self.state.highlighted_index;
        } else if self.state.highlighted_index >= self.state.scroll.saturating_add(window) {
            self.state.scroll = self
                .state
                .highlighted_index
                .saturating_sub(window.saturating_sub(1));
        }
        let max_scroll = len.saturating_sub(window);
        self.state.scroll = self.state.scroll.min(max_scroll);
    }

    fn apply_theme_to_self(&mut self, theme: Theme) {
        let border = theme.fgbg_or_default(THEME_BORDER);
        let border_focus = theme.fgbg_or_default(THEME_BORDER_FOCUS);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let input_fg = theme.color_or_default("system.input.default.fg", normal.fg);
        let input_bg = theme.color_or_default("system.input.default.bg", normal.bg);
        let primary = theme.fgbg_or_default(THEME_PRIMARY);
        let border_kind =
            BorderType::from_theme_value(&theme.text_or_default(THEME_BORDER_TYPE, "rounded"));
        let overlay_border_kind = BorderType::from_theme_value(
            &theme.text_or_default("system.select.dropdown.border.type", "rounded"),
        );
        if !self.show_border_override {
            self.chrome.set_border_type(border_kind);
        }
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_style(Style::default().fg(border.fg))
                .with_theme(&theme),
        );
        self.chrome
            .set_focused_border_style(Style::default().fg(border_focus.fg));
        self.chrome
            .set_hovered_border_style(Style::default().fg(border_focus.fg));
        if !self.overlay_border_override {
            self.overlay_border.set_visual(
                self.overlay_border
                    .visual()
                    .clone()
                    .with_border_type(overlay_border_kind),
            );
        }
        self.state.text_style = Style::default().fg(input_fg).bg(input_bg);
        let chevron_colors = theme
            .resolve_fgbg("system.select.default")
            .unwrap_or_else(|| {
                crate::themes::FgBg::new(
                    theme.color_or_default("system.input.default.fg", input_fg),
                    theme.color_or_default("system.input.default.bg", input_bg),
                )
            });
        self.state.chevron_style = Style::default().fg(chevron_colors.fg).bg(chevron_colors.bg);
        self.state.closed_chevron = theme.resolve_text("system.select.default.glyph");
        self.state.show_unfocused_chevron =
            theme.bool_or_default("system.select.default.show_unfocused", true);
        self.state.highlight_style = Style::default().bg(primary.bg).fg(primary.fg);
        self.overlay_border.set_visual(
            self.overlay_border
                .visual()
                .clone()
                .with_style(Style::default().fg(border_focus.fg)),
        );
        self.state.checked_glyph = theme
            .resolve_text("system.checkbox.glyph.selected.glyph")
            .unwrap_or_else(|| DEFAULT_CHECKED_GLYPH.to_string());
        self.state.unchecked_glyph = theme
            .resolve_text("system.checkbox.glyph.default.glyph")
            .unwrap_or_else(|| DEFAULT_UNCHECKED_GLYPH.to_string());
        self.state.check_style = Style::default()
            .fg(theme
                .resolve_color("system.checkbox.glyph.default.fg")
                .unwrap_or(Color::Gray))
            .bg(theme
                .resolve_color("system.checkbox.glyph.default.bg")
                .unwrap_or(Color::Rgb(32, 32, 32)));
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for SelectMultiple<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for SelectMultiple<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for SelectMultiple<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> HandleEvent for SelectMultiple<Id> {
    fn handles_pointer(&self, area: Rect, column: u16, row: u16) -> bool {
        let info = self.render_info(area, terminal_frame_area(area));
        point_inside_multiple(&info, column, row)
            || point_inside_multiple_dropdown(&info, column, row)
    }

    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        self.clamp_state();
        match event {
            UiRawEvent::Activate => {
                if self.focused {
                    self.state.is_open = !self.state.is_open;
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
                    KeyCode::Enter => {
                        self.state.is_open = !self.state.is_open;
                        EventResult::Handled
                    }
                    KeyCode::Char(' ') => {
                        if self.state.is_open {
                            self.toggle_highlighted(bus);
                        } else {
                            self.state.is_open = true;
                        }
                        EventResult::Handled
                    }
                    KeyCode::Up => {
                        if self.state.is_open {
                            self.state.highlighted_index =
                                self.state.highlighted_index.saturating_sub(1);
                            self.ensure_visible();
                            EventResult::Handled
                        } else {
                            EventResult::Bubble
                        }
                    }
                    KeyCode::Down => {
                        if self.state.is_open {
                            if !self.model.items.is_empty() {
                                self.state.highlighted_index = (self.state.highlighted_index + 1)
                                    .min(self.model.items.len() - 1);
                                self.ensure_visible();
                            }
                            EventResult::Handled
                        } else {
                            EventResult::Bubble
                        }
                    }
                    KeyCode::Esc => {
                        if self.state.is_open {
                            self.state.is_open = false;
                            EventResult::Handled
                        } else {
                            EventResult::Bubble
                        }
                    }
                    _ => EventResult::Bubble,
                }
            }
            UiRawEvent::MouseMove { column, row } => {
                let info = self.render_info(area, terminal_frame_area(area));
                self.hovered = point_inside_multiple(&info, column, row)
                    || point_inside_multiple_dropdown(&info, column, row);
                if self.state.is_open
                    && let Some(index) =
                        dropdown_index_from_point(&info, &self.state, &self.model, column, row)
                {
                    self.state.highlighted_index = index;
                    if let Some(item) = self.model.items.get(index) {
                        bus.publish(UiAction::ComponentEvent {
                            component: UiComponentType::Popup,
                            id: self.id.clone().into(),
                            event: UiComponentEvent::HighlightChanged,
                            payload: UiActionPayload::default()
                                .with_index(index)
                                .with_key(item.key.clone())
                                .with_value(item.value.clone()),
                        });
                    }
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseDown { column, row } => {
                let info = self.render_info(area, terminal_frame_area(area));
                if point_inside_multiple(&info, column, row) {
                    self.focused = true;
                    self.state.is_open = !self.state.is_open;
                    return EventResult::Handled;
                }
                if self.state.is_open
                    && let Some(index) =
                        dropdown_index_from_point(&info, &self.state, &self.model, column, row)
                {
                    self.state.highlighted_index = index;
                    if let Some(item) = self.model.items.get(index) {
                        bus.publish(UiAction::ComponentEvent {
                            component: UiComponentType::Popup,
                            id: self.id.clone().into(),
                            event: UiComponentEvent::ItemCommitted,
                            payload: UiActionPayload::default()
                                .with_index(index)
                                .with_key(item.key.clone())
                                .with_value(item.value.clone()),
                        });
                    }
                    self.toggle_highlighted(bus);
                    return EventResult::Handled;
                }
                if self.state.is_open {
                    self.state.is_open = false;
                    bus.publish(UiAction::ComponentEvent {
                        component: UiComponentType::Popup,
                        id: self.id.clone().into(),
                        event: UiComponentEvent::Closed,
                        payload: UiActionPayload::default(),
                    });
                    return EventResult::Bubble;
                }
                EventResult::Bubble
            }
            UiRawEvent::ScrollUp { .. } => {
                if self.state.is_open {
                    self.state.scroll = self.state.scroll.saturating_sub(1);
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::ScrollDown { .. } => {
                if self.state.is_open {
                    self.state.scroll =
                        (self.state.scroll + 1).min(self.model.len().saturating_sub(1));
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            _ => EventResult::Bubble,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for SelectMultiple<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(resolved_theme.clone());
        let mut state = resolved.state.clone();
        let border =
            resolved
                .chrome
                .resolved_visual(&resolved_theme, resolved.focused, resolved.hovered);
        let mut overlay_border = resolved.overlay_border.clone();
        if resolved.focused || resolved.hovered {
            state.text_style = Style::default().fg(Color::LightCyan);
            let chevron_focus_colors = resolved_theme
                .resolve_fgbg("system.select.focus")
                .unwrap_or_else(|| {
                    crate::themes::FgBg::new(
                        resolved_theme.color_or_default("system.input.focus.fg", Color::LightCyan),
                        resolved_theme.color_or_default("system.input.focus.bg", Color::Black),
                    )
                });
            state.chevron_style = Style::default()
                .fg(chevron_focus_colors.fg)
                .bg(chevron_focus_colors.bg);
            overlay_border.set_visual(
                overlay_border
                    .visual()
                    .clone()
                    .with_style(Style::default().fg(Color::LightCyan)),
            );
            state.highlight_style = Style::default().bg(Color::LightCyan).fg(Color::Black);
        }
        draw_select_multiple(
            frame,
            area,
            &resolved.model,
            &resolved.selected_keys,
            &state,
            border,
            overlay_border,
            resolved.desired_width(),
            resolved.chrome.border().title_text().unwrap_or(""),
        );
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for SelectMultiple<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            let width = self
                .state
                .control_width
                .unwrap_or(self.desired_width())
                .max(4);
            let height = if self.chrome.visual().has_border() {
                3
            } else {
                1
            };
            self.size_constraint
                .apply_to(ComponentSize::new(width, height))
        })
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> SetValue for SelectMultiple<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        let keys: Vec<String> = match value {
            ComponentValue::Text(text) => vec![text],
            ComponentValue::Multiple(values) => values
                .into_iter()
                .filter_map(|value| match value {
                    ComponentValue::Text(text) => Some(text),
                    _ => None,
                })
                .collect(),
            ComponentValue::Numeric(_) | ComponentValue::Decimal(_) => return false,
        };

        let desired: HashSet<String> = self
            .model
            .items
            .iter()
            .filter(|item| {
                keys.iter()
                    .any(|key| key == &item.key || key == &item.value)
            })
            .map(|item| item.key.clone())
            .collect();

        let mut changed = false;
        for index in 0..self.model.items.len() {
            let key = self.model.items[index].key.clone();
            let should_select = desired.contains(&key);
            if self.is_selected(&key) != should_select {
                let mut ignored_bus = EventBus::new();
                changed |= self.set_selected_index(index, should_select, &mut ignored_bus);
            }
        }
        changed
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for SelectMultiple<Id> {
    fn value(&self) -> ComponentValue {
        ComponentValue::Multiple(
            self.model
                .items
                .iter()
                .filter(|item| self.selected_keys.contains(&item.key))
                .map(|item| ComponentValue::Text(item.value.clone()))
                .collect(),
        )
    }
}

pub fn draw_select_multiple(
    frame: &mut Frame<'_>,
    area: Rect,
    model: &KeyValueModel,
    selected_keys: &HashSet<String>,
    state: &SelectMultipleState,
    control_border: BorderStyle,
    overlay_border: ComponentBorder<()>,
    desired_width: u16,
    title: &str,
) -> SelectRenderInfo {
    let info = measure_select_multiple(
        area,
        model,
        state,
        &control_border,
        &overlay_border,
        desired_width,
        frame.area(),
        title,
    );
    if info.control_outer.width == 0 || info.control_outer.height == 0 {
        return SelectRenderInfo::default();
    }

    let value = {
        let values: Vec<&str> = model
            .items
            .iter()
            .filter(|item| selected_keys.contains(&item.key))
            .map(|item| item.value.as_str())
            .collect();
        if values.is_empty() {
            state.placeholder.as_str().to_string()
        } else {
            values.join(", ")
        }
    };

    if control_border.has_border() {
        let _ = control_border
            .clone()
            .with_title(title)
            .render(frame, info.control_outer);
    }

    if info.control_content.width > 0 && info.control_content.height > 0 {
        let show_chevron = state.is_open || state.show_unfocused_chevron;
        let chevron = if state.is_open {
            Some("\u{25B2}".to_string())
        } else if show_chevron {
            state.closed_chevron.clone()
        } else {
            None
        };
        let reserved_chevron_width = chevron
            .as_ref()
            .map(|value| screen_width(value).saturating_add(1).min(u16::MAX as usize) as u16)
            .unwrap_or(0);
        let txt_w = info
            .control_content
            .width
            .saturating_sub(reserved_chevron_width) as usize;
        let clipped = clip_to_width(&value, txt_w);
        let mut spans = vec![Span::styled(
            format!(
                "{}{}",
                clipped,
                " ".repeat(txt_w.saturating_sub(screen_width(&clipped)))
            ),
            state.text_style,
        )];
        if let Some(chevron) = chevron {
            spans.push(Span::styled(" ", state.text_style));
            spans.push(Span::styled(chevron, state.chevron_style));
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), info.control_content);
    }

    if !state.is_open || model.len() == 0 {
        return info;
    }

    if info.dropdown.outer.is_none() {
        return info;
    }
    draw_popup_list(
        frame,
        info.dropdown,
        false,
        &PopupListStyle {
            border: overlay_border,
        },
        desired_width as usize,
        model.len(),
        state.scroll,
        |index: usize, row_w: usize| {
            let item = &model.items[index];
            let glyph = if selected_keys.contains(&item.key) {
                state.checked_glyph.as_str()
            } else {
                state.unchecked_glyph.as_str()
            };
            let row_style = if index == state.highlighted_index {
                state.highlight_style
            } else {
                state.text_style
            };
            let separator_style = if selected_keys.contains(&item.key) {
                row_style
            } else if index == state.highlighted_index {
                state.highlight_style.add_modifier(Modifier::DIM)
            } else {
                state.check_style.add_modifier(Modifier::DIM)
            };
            let glyph_width = screen_width(glyph);
            let text_width = row_w.saturating_sub(glyph_width.saturating_add(1));
            let clipped_text = clip_to_width(&item.value, text_width);
            let padded_text = format!(
                "{}{}",
                clipped_text,
                " ".repeat(text_width.saturating_sub(screen_width(&clipped_text)))
            );
            let glyph_style = if index == state.highlighted_index {
                state
                    .check_style
                    .fg(state.highlight_style.fg.unwrap_or(Color::Reset))
                    .bg(state.highlight_style.bg.unwrap_or(Color::Reset))
            } else {
                state.check_style
            };
            Line::from(vec![
                Span::styled(glyph.to_string(), glyph_style),
                Span::styled(" ", separator_style),
                Span::styled(padded_text, row_style),
            ])
        },
    );

    info
}

pub fn measure_select_multiple(
    area: Rect,
    model: &KeyValueModel,
    state: &SelectMultipleState,
    control_border: &BorderStyle,
    overlay_border: &ComponentBorder<()>,
    desired_width: u16,
    frame_area: Rect,
    title: &str,
) -> SelectRenderInfo {
    if area.width == 0 || area.height == 0 {
        return SelectRenderInfo::default();
    }

    let used_outer_w = if let Some(w) = state.control_width {
        w.min(area.width).max(4)
    } else {
        match state.width_mode {
            SelectWidthMode::Fill => area.width,
            SelectWidthMode::FitContent => desired_width.min(area.width).max(4),
        }
    };
    let used_outer_h = if control_border.has_border() {
        area.height.max(1)
    } else {
        1
    };
    let outer = Rect::new(area.x, area.y, used_outer_w, used_outer_h);

    let control_outer = inset_rect(outer, state.padding.margin);
    if control_outer.width == 0 || control_outer.height == 0 {
        return SelectRenderInfo::default();
    }

    let control_content = if control_border.has_border() {
        let Some(content) = control_border
            .clone()
            .with_title(title)
            .content_area(control_outer)
        else {
            return SelectRenderInfo::default();
        };
        inset_rect(content, state.padding.padding)
    } else {
        inset_rect(control_outer, state.padding.padding)
    };

    let mut render = SelectRenderInfo {
        control_outer,
        control_content,
        dropdown: PopupListRenderInfo::default(),
    };

    if !state.is_open || model.len() == 0 {
        return render;
    }

    render.dropdown = measure_popup_list(
        control_outer,
        frame_area,
        false,
        &PopupListStyle {
            border: overlay_border.clone(),
        },
        control_outer.width.max(4),
        model.len(),
        state.max_dropdown_rows,
    );
    render
}

pub fn dropdown_index_from_point(
    info: &SelectRenderInfo,
    state: &SelectMultipleState,
    model: &KeyValueModel,
    x: u16,
    y: u16,
) -> Option<usize> {
    popup_index_from_point(info.dropdown, state.scroll, model.len(), x, y)
}

pub fn point_inside_multiple(info: &SelectRenderInfo, x: u16, y: u16) -> bool {
    in_rect(info.control_outer, x, y)
}

pub fn point_inside_multiple_dropdown(info: &SelectRenderInfo, x: u16, y: u16) -> bool {
    point_inside_popup(info.dropdown, x, y)
}

fn in_rect(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x
        && x < rect.x.saturating_add(rect.width)
        && y >= rect.y
        && y < rect.y.saturating_add(rect.height)
}

fn terminal_frame_area(fallback: Rect) -> Rect {
    if let Ok((width, height)) = crossterm::terminal::size() {
        Rect::new(
            0,
            0,
            width.max(fallback.x.saturating_add(fallback.width)),
            height.max(fallback.y.saturating_add(fallback.height)),
        )
    } else {
        fallback
    }
}
