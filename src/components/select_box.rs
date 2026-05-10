use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use std::hash::Hash;

use crate::components::border::{
    BorderPropagation, BorderStyle, BorderType, ComponentBorder, ControlChrome,
};
use crate::components::padding::{Padding, inset_rect};
use crate::components::popup_list::{
    PopupListRenderInfo, PopupListStyle, draw_popup_list, measure_popup_list, point_inside_popup,
    popup_index_from_point, popup_scroll_pane_state,
};
use crate::components::scroll_pane::{
    ScrollDragState, ScrollTrackHit, drag_scroll_to_offset, scroll_arrow_hit, scroll_track_hit,
    start_scroll_drag,
};
use crate::prelude::BorderPropagation::Local;
use crate::system::{EventBus, Id as CoreId, TooltipBehavior, TooltipTarget};
use crate::text::{clip_to_width, screen_width, write_styled_line};
use crate::themes::{
    THEME_BORDER, THEME_BORDER_FOCUS, THEME_BORDER_TYPE, THEME_NORMAL, THEME_PRIMARY, Theme,
};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, SetValue, SizeConstraint, ThemeBinding, Themed, UiAction,
    UiActionPayload, UiComponentEvent, UiComponentType, UiRawEvent,
    paint_horizontal_gradient_background,
};

#[derive(Clone, Debug)]
pub struct KeyValueItem {
    pub key: String,
    pub value: String,
}

impl KeyValueItem {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

pub trait SelectDataModel {
    fn len(&self) -> usize;
    fn key_at(&self, index: usize) -> Option<&str>;
    fn value_at(&self, index: usize) -> Option<&str>;

    fn max_value_width(&self) -> usize {
        let mut max_w = 0usize;
        for i in 0..self.len() {
            if let Some(v) = self.value_at(i) {
                max_w = max_w.max(screen_width(v));
            }
        }
        max_w
    }
}

#[derive(Clone, Debug, Default)]
pub struct KeyValueModel {
    pub items: Vec<KeyValueItem>,
}

impl KeyValueModel {
    pub fn new(items: Vec<KeyValueItem>) -> Self {
        Self { items }
    }
}

impl SelectDataModel for KeyValueModel {
    fn len(&self) -> usize {
        self.items.len()
    }

    fn key_at(&self, index: usize) -> Option<&str> {
        self.items.get(index).map(|i| i.key.as_str())
    }

    fn value_at(&self, index: usize) -> Option<&str> {
        self.items.get(index).map(|i| i.value.as_str())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum SelectWidthMode {
    #[default]
    FitContent,
    Fill,
}

#[derive(Clone, Debug)]
pub struct SelectBoxState {
    pub selected_index: usize,
    pub highlighted_index: usize,
    pub is_open: bool,
    pub scroll: usize,
    pub placeholder: String,
    pub text_style: Style,
    pub chevron_style: Style,
    pub closed_chevron: Option<String>,
    pub show_unfocused_chevron: bool,
    pub highlight_style: Style,
    pub max_dropdown_rows: usize,
    pub width_mode: SelectWidthMode,
    pub control_width: Option<u16>,
    pub padding: Padding,
}

impl Default for SelectBoxState {
    fn default() -> Self {
        Self {
            selected_index: 0,
            highlighted_index: 0,
            is_open: false,
            scroll: 0,
            placeholder: "Select...".to_string(),
            text_style: Style::default(),
            chevron_style: Style::default().fg(Color::LightCyan),
            closed_chevron: Some("\u{25BC}".to_string()),
            show_unfocused_chevron: true,
            highlight_style: Style::default().add_modifier(Modifier::REVERSED),
            max_dropdown_rows: 8,
            width_mode: SelectWidthMode::FitContent,
            control_width: None,
            padding: Padding::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectAction {
    ToggleOpen,
    Open,
    Close,
    MoveUp,
    MoveDown,
    PageUp,
    PageDown,
    Home,
    End,
    Confirm,
    ScrollUp,
    ScrollDown,
}

#[derive(Clone, Debug, Default)]
pub struct SelectActionResult {
    pub changed: bool,
    pub selected_key: Option<String>,
    pub selected_value: Option<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SelectRenderInfo {
    pub control_outer: Rect,
    pub control_content: Rect,
    pub dropdown: PopupListRenderInfo,
}

#[derive(Clone, Debug)]
pub struct SelectBox<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    model: KeyValueModel,
    state: SelectBoxState,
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
    scroll_drag: Option<ScrollDragState>,
}

impl<Id: Clone + Eq + Hash + 'static> SelectBox<Id> {
    pub fn new(id: Id, model: KeyValueModel) -> Self {
        Self {
            id,
            model,
            state: SelectBoxState::default(),
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.select.border"),
            overlay_border: ComponentBorder::from_style(
                BorderStyle::new().with_border_type(BorderType::Rounded),
            ),
            size_constraint: SizeConstraint::default(),
            focused: false,
            hovered: false,
            theme_binding: ThemeBinding::default(),
            show_border_override: false,
            overlay_border_override: false,
            border_kind_override: false,
            tooltip: TooltipBehavior::default(),
            scroll_drag: None,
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

    pub fn with_selected_index(mut self, selected_index: usize) -> Self {
        self.state.selected_index = selected_index;
        self.state.highlighted_index = selected_index;
        clamp_state(&mut self.state, &self.model);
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
        let next = self
            .overlay_border
            .visual()
            .clone()
            .with_border_type(if show_overlay_border {
                self.overlay_border.visual().border_type()
            } else {
                BorderType::None
            });
        self.overlay_border.set_visual(next);
        self.overlay_border_override = true;
        self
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

    pub fn selected_item(&self) -> Option<&KeyValueItem> {
        self.model.items.get(self.state.selected_index)
    }

    pub fn state(&self) -> &SelectBoxState {
        &self.state
    }

    /// Replace the dropdown model in-place. Resets selection to index 0,
    /// closes any open dropdown, and clears scroll. Used when the available
    /// options change at runtime (e.g. params dropdown reacting to a
    /// strategy-kind change).
    pub fn set_model(&mut self, model: KeyValueModel) {
        self.model = model;
        self.state.selected_index = 0;
        self.state.highlighted_index = 0;
        self.state.scroll = 0;
        self.state.is_open = false;
        clamp_state(&mut self.state, &self.model);
    }

    /// Direct read-only access to the current model.
    pub fn model(&self) -> &KeyValueModel {
        &self.model
    }

    pub fn tooltip_at(&self, area: Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        self.tooltip.target_at(self.id.clone(), area, column, row)
    }
}

pub fn apply_select_action<M: SelectDataModel>(
    state: &mut SelectBoxState,
    model: &M,
    action: SelectAction,
) -> SelectActionResult {
    clamp_state(state, model);
    let len = model.len();
    if len == 0 {
        state.is_open = false;
        return SelectActionResult::default();
    }

    let mut result = SelectActionResult::default();
    match action {
        SelectAction::ToggleOpen => {
            state.is_open = !state.is_open;
            if state.is_open {
                state.highlighted_index = state.selected_index.min(len - 1);
                ensure_visible(state, len);
            }
        }
        SelectAction::Open => {
            state.is_open = true;
            state.highlighted_index = state.selected_index.min(len - 1);
            ensure_visible(state, len);
        }
        SelectAction::Close => state.is_open = false,
        SelectAction::MoveUp => {
            if state.is_open {
                state.highlighted_index = state.highlighted_index.saturating_sub(1);
                ensure_visible(state, len);
            }
        }
        SelectAction::MoveDown => {
            if state.is_open {
                state.highlighted_index = (state.highlighted_index + 1).min(len - 1);
                ensure_visible(state, len);
            }
        }
        SelectAction::PageUp => {
            if state.is_open {
                let page = state.max_dropdown_rows.max(1);
                state.highlighted_index = state.highlighted_index.saturating_sub(page);
                ensure_visible(state, len);
            }
        }
        SelectAction::PageDown => {
            if state.is_open {
                let page = state.max_dropdown_rows.max(1);
                state.highlighted_index = (state.highlighted_index + page).min(len - 1);
                ensure_visible(state, len);
            }
        }
        SelectAction::Home => {
            if state.is_open {
                state.highlighted_index = 0;
                ensure_visible(state, len);
            }
        }
        SelectAction::End => {
            if state.is_open {
                state.highlighted_index = len - 1;
                ensure_visible(state, len);
            }
        }
        SelectAction::ScrollUp => {
            if state.is_open {
                state.scroll = state.scroll.saturating_sub(1);
            }
        }
        SelectAction::ScrollDown => {
            if state.is_open {
                state.scroll = (state.scroll + 1).min(len.saturating_sub(1));
            }
        }
        SelectAction::Confirm => {
            if state.is_open {
                state.selected_index = state.highlighted_index.min(len - 1);
                state.is_open = false;
                result.changed = true;
                result.selected_key = model.key_at(state.selected_index).map(ToString::to_string);
                result.selected_value = model
                    .value_at(state.selected_index)
                    .map(ToString::to_string);
            }
        }
    }
    clamp_state(state, model);
    result
}

pub fn draw_select_box<M: SelectDataModel>(
    frame: &mut Frame,
    area: Rect,
    model: &M,
    state: &SelectBoxState,
    control_border: &BorderStyle,
    overlay_border: &ComponentBorder<()>,
    title: &str,
) -> SelectRenderInfo {
    if area.width == 0 || area.height == 0 {
        return SelectRenderInfo::default();
    }

    let value = if model.len() == 0 {
        state.placeholder.as_str()
    } else {
        model
            .value_at(state.selected_index.min(model.len() - 1))
            .unwrap_or(state.placeholder.as_str())
    };

    let desired_content_w = (model
        .max_value_width()
        .max(screen_width(&state.placeholder))
        + 4) as u16;
    let desired_outer_w = desired_content_w
        .saturating_add(state.padding.width_overhead())
        .saturating_add(control_border.width_overhead());
    let used_outer_w = if let Some(w) = state.control_width {
        w.min(area.width).max(4)
    } else {
        match state.width_mode {
            SelectWidthMode::Fill => area.width,
            SelectWidthMode::FitContent => desired_outer_w.min(area.width).max(4),
        }
    };
    let desired_outer_h = 1u16
        .saturating_add(state.padding.height_overhead())
        .saturating_add(control_border.height_overhead());
    let used_outer_h = desired_outer_h.min(area.height.max(1)).max(1);
    let outer = Rect::new(area.x, area.y, used_outer_w, used_outer_h);

    let control_outer = inset_rect(outer, state.padding.margin);
    if control_outer.width == 0 || control_outer.height == 0 {
        return SelectRenderInfo::default();
    }

    let control_content = if control_border.has_border() {
        let themed_border = control_border.clone().with_title(title);
        if let Some(inner) = themed_border.content_area(control_outer) {
            let _ = themed_border.render(frame, control_outer);
            inset_rect(inner, state.padding.padding)
        } else {
            inset_rect(control_outer, state.padding.padding)
        }
    } else {
        inset_rect(control_outer, state.padding.padding)
    };

    if control_outer.width > 0 && control_outer.height > 0 {
        fill_rect(frame.buffer_mut(), control_outer, state.text_style);
    }

    if control_content.width > 0 && control_content.height > 0 {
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
            .map(|value| screen_width(value) as u16)
            .unwrap_or(0);
        let txt_w = control_content.width.saturating_sub(reserved_chevron_width) as usize;
        let clipped = clip_to_width(value, txt_w);
        let clipped_width = screen_width(&clipped);
        let mut spans = vec![Span::styled(
            format!(
                "{clipped}{}",
                " ".repeat(txt_w.saturating_sub(clipped_width))
            ),
            state.text_style,
        )];
        if let Some(chevron) = chevron {
            spans.push(Span::styled(chevron, state.chevron_style));
        }
        let line = Line::from(spans);
        write_styled_line(frame.buffer_mut(), control_content, &line);
    }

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
        frame.area(),
        false,
        &PopupListStyle {
            border: overlay_border.clone(),
        },
        control_outer.width.max(4),
        model.len(),
        state.max_dropdown_rows,
    );
    if render.dropdown.outer.is_none() {
        return render;
    }
    draw_popup_list(
        frame,
        render.dropdown,
        false,
        &PopupListStyle {
            border: overlay_border.clone(),
        },
        model.max_value_width(),
        model.len(),
        state.scroll,
        |i, row_w| {
            let label = model.value_at(i).unwrap_or("");
            let style = if i == state.highlighted_index {
                state.highlight_style
            } else {
                state.text_style
            };
            let clipped = clip_to_width(label, row_w);
            let clipped_width = screen_width(&clipped);
            Line::from(Span::styled(
                format!(
                    "{clipped}{}",
                    " ".repeat(row_w.saturating_sub(clipped_width))
                ),
                style,
            ))
        },
    );
    render
}

pub fn measure_select_box<M: SelectDataModel>(
    area: Rect,
    model: &M,
    state: &SelectBoxState,
    control_border: &BorderStyle,
    overlay_border: &ComponentBorder<()>,
    frame_area: Rect,
    title: &str,
) -> SelectRenderInfo {
    if area.width == 0 || area.height == 0 {
        return SelectRenderInfo::default();
    }

    let desired_content_w = (model
        .max_value_width()
        .max(screen_width(&state.placeholder))
        + 4) as u16;
    let desired_outer_w = desired_content_w
        .saturating_add(state.padding.width_overhead())
        .saturating_add(control_border.width_overhead());
    let used_outer_w = if let Some(w) = state.control_width {
        w.min(area.width).max(4)
    } else {
        match state.width_mode {
            SelectWidthMode::Fill => area.width,
            SelectWidthMode::FitContent => desired_outer_w.min(area.width).max(4),
        }
    };
    let desired_outer_h = 1u16
        .saturating_add(state.padding.height_overhead())
        .saturating_add(control_border.height_overhead());
    let used_outer_h = desired_outer_h.min(area.height.max(1)).max(1);
    let outer = Rect::new(area.x, area.y, used_outer_w, used_outer_h);

    let control_outer = inset_rect(outer, state.padding.margin);
    if control_outer.width == 0 || control_outer.height == 0 {
        return SelectRenderInfo::default();
    }

    let control_content = if control_border.has_border() {
        let themed_border = control_border.clone().with_title(title);
        if let Some(inner) = themed_border.content_area(control_outer) {
            inset_rect(inner, state.padding.padding)
        } else {
            inset_rect(control_outer, state.padding.padding)
        }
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

pub fn dropdown_index_from_point<M: SelectDataModel>(
    info: &SelectRenderInfo,
    state: &SelectBoxState,
    model: &M,
    x: u16,
    y: u16,
) -> Option<usize> {
    popup_index_from_point(info.dropdown, state.scroll, model.len(), x, y)
}

pub fn point_inside_select(info: &SelectRenderInfo, x: u16, y: u16) -> bool {
    in_rect(info.control_outer, x, y)
}

pub fn point_inside_dropdown(info: &SelectRenderInfo, x: u16, y: u16) -> bool {
    point_inside_popup(info.dropdown, x, y)
}

fn in_rect(r: Rect, x: u16, y: u16) -> bool {
    x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
}

fn fill_rect(buf: &mut ratatui::buffer::Buffer, area: Rect, style: Style) {
    for y in area.y..area.y.saturating_add(area.height) {
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_symbol(" ");
                cell.set_style(style);
            }
        }
    }
}

fn clamp_state<M: SelectDataModel>(state: &mut SelectBoxState, model: &M) {
    let len = model.len();
    if len == 0 {
        state.selected_index = 0;
        state.highlighted_index = 0;
        state.scroll = 0;
        state.is_open = false;
        return;
    }
    state.selected_index = state.selected_index.min(len - 1);
    state.highlighted_index = state.highlighted_index.min(len - 1);
    let max_scroll = len.saturating_sub(state.max_dropdown_rows.max(1));
    state.scroll = state.scroll.min(max_scroll);
}

fn ensure_visible(state: &mut SelectBoxState, len: usize) {
    if len == 0 {
        state.scroll = 0;
        return;
    }
    let window = state.max_dropdown_rows.max(1);
    if state.highlighted_index < state.scroll {
        state.scroll = state.highlighted_index;
    } else if state.highlighted_index >= state.scroll.saturating_add(window) {
        state.scroll = state
            .highlighted_index
            .saturating_sub(window.saturating_sub(1));
    }
    let max_scroll = len.saturating_sub(window);
    state.scroll = state.scroll.min(max_scroll);
}

fn set_scroll<M: SelectDataModel>(state: &mut SelectBoxState, model: &M, scroll: usize) {
    let len = model.len();
    let max_scroll = len.saturating_sub(state.max_dropdown_rows.max(1));
    state.scroll = scroll.min(max_scroll);
    keep_highlight_in_window(state, model);
}

fn keep_highlight_in_window<M: SelectDataModel>(state: &mut SelectBoxState, model: &M) {
    let len = model.len();
    if len == 0 {
        state.highlighted_index = 0;
        state.scroll = 0;
        return;
    }
    let window = state.max_dropdown_rows.max(1);
    let first = state.scroll.min(len - 1);
    let last = first.saturating_add(window.saturating_sub(1)).min(len - 1);
    if state.highlighted_index < first {
        state.highlighted_index = first;
    } else if state.highlighted_index > last {
        state.highlighted_index = last;
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for SelectBox<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for SelectBox<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for SelectBox<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> HandleEvent for SelectBox<Id> {
    fn handles_pointer(&self, area: Rect, column: u16, row: u16) -> bool {
        let overlay_border = self.overlay_border.clone();
        let theme = self.theme_binding.resolve(&Theme::default());
        let chrome_border = self
            .chrome
            .resolved_visual(&theme, self.focused, self.hovered);
        let info = measure_select_box(
            area,
            &self.model,
            &self.state,
            &chrome_border,
            &overlay_border,
            terminal_frame_area(area),
            self.chrome.border().title_text().unwrap_or(""),
        );
        point_inside_select(&info, column, row) || point_inside_dropdown(&info, column, row)
    }

    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        let frame_area = terminal_frame_area(area);
        let overlay_border = self.overlay_border.clone();
        let theme = self.theme_binding.resolve(&Theme::default());
        let chrome_border = self
            .chrome
            .resolved_visual(&theme, self.focused, self.hovered);
        let info = measure_select_box(
            area,
            &self.model,
            &self.state,
            &chrome_border,
            &overlay_border,
            frame_area,
            self.chrome.border().title_text().unwrap_or(""),
        );
        match event {
            UiRawEvent::Activate => {
                let _ = apply_select_action(&mut self.state, &self.model, SelectAction::ToggleOpen);
                EventResult::Handled
            }
            UiRawEvent::KeyPress(key) => {
                if !self.focused {
                    return EventResult::Bubble;
                }
                match key.code {
                    crossterm::event::KeyCode::Enter => {
                        if self.state.is_open {
                            let result = apply_select_action(
                                &mut self.state,
                                &self.model,
                                SelectAction::Confirm,
                            );
                            self.emit_selection_action(result, bus);
                        } else {
                            let _ = apply_select_action(
                                &mut self.state,
                                &self.model,
                                SelectAction::Open,
                            );
                        }
                        EventResult::Handled
                    }
                    crossterm::event::KeyCode::Up => {
                        let _ =
                            apply_select_action(&mut self.state, &self.model, SelectAction::MoveUp);
                        EventResult::Handled
                    }
                    crossterm::event::KeyCode::Down => {
                        let _ = apply_select_action(
                            &mut self.state,
                            &self.model,
                            SelectAction::MoveDown,
                        );
                        EventResult::Handled
                    }
                    crossterm::event::KeyCode::PageUp => {
                        let _ =
                            apply_select_action(&mut self.state, &self.model, SelectAction::PageUp);
                        EventResult::Handled
                    }
                    crossterm::event::KeyCode::PageDown => {
                        let _ = apply_select_action(
                            &mut self.state,
                            &self.model,
                            SelectAction::PageDown,
                        );
                        EventResult::Handled
                    }
                    crossterm::event::KeyCode::Home => {
                        let _ =
                            apply_select_action(&mut self.state, &self.model, SelectAction::Home);
                        EventResult::Handled
                    }
                    crossterm::event::KeyCode::End => {
                        let _ =
                            apply_select_action(&mut self.state, &self.model, SelectAction::End);
                        EventResult::Handled
                    }
                    crossterm::event::KeyCode::Esc if self.state.is_open => {
                        let _ =
                            apply_select_action(&mut self.state, &self.model, SelectAction::Close);
                        EventResult::Handled
                    }
                    crossterm::event::KeyCode::Tab | crossterm::event::KeyCode::BackTab
                        if self.state.is_open =>
                    {
                        let _ =
                            apply_select_action(&mut self.state, &self.model, SelectAction::Close);
                        EventResult::Bubble
                    }
                    _ => EventResult::Bubble,
                }
            }
            UiRawEvent::ScrollUp { .. } => {
                if !self.state.is_open {
                    return EventResult::Bubble;
                }
                let _ = apply_select_action(&mut self.state, &self.model, SelectAction::ScrollUp);
                keep_highlight_in_window(&mut self.state, &self.model);
                EventResult::Handled
            }
            UiRawEvent::ScrollDown { .. } => {
                if !self.state.is_open {
                    return EventResult::Bubble;
                }
                let _ = apply_select_action(&mut self.state, &self.model, SelectAction::ScrollDown);
                keep_highlight_in_window(&mut self.state, &self.model);
                EventResult::Handled
            }
            UiRawEvent::MoveUp
            | UiRawEvent::MoveDown
            | UiRawEvent::ScrollLeft { .. }
            | UiRawEvent::ScrollRight { .. } => EventResult::Bubble,
            UiRawEvent::MouseMove { column, row } => {
                self.hovered = point_inside_select(&info, column, row);
                if self.state.is_open && point_inside_dropdown(&info, column, row) {
                    if let Some(idx) =
                        dropdown_index_from_point(&info, &self.state, &self.model, column, row)
                    {
                        self.state.highlighted_index = idx;
                        if let Some(item) = self.model.items.get(idx) {
                            bus.publish(UiAction::ComponentEvent {
                                component: UiComponentType::Popup,
                                id: self.id.clone().into(),
                                event: UiComponentEvent::HighlightChanged,
                                payload: UiActionPayload::default()
                                    .with_index(idx)
                                    .with_key(item.key.clone())
                                    .with_value(item.value.clone()),
                            });
                        }
                        return EventResult::Handled;
                    }
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseDown { column, row } => {
                if point_inside_select(&info, column, row) {
                    self.focused = true;
                    let _ =
                        apply_select_action(&mut self.state, &self.model, SelectAction::ToggleOpen);
                    return EventResult::Handled;
                }
                if self.state.is_open && point_inside_dropdown(&info, column, row) {
                    if self.handle_dropdown_scrollbar_mouse_down(&info, column, row) {
                        return EventResult::Handled;
                    }
                    if let Some(idx) =
                        dropdown_index_from_point(&info, &self.state, &self.model, column, row)
                    {
                        self.state.highlighted_index = idx;
                        if let Some(item) = self.model.items.get(idx) {
                            bus.publish(UiAction::ComponentEvent {
                                component: UiComponentType::Popup,
                                id: self.id.clone().into(),
                                event: UiComponentEvent::ItemCommitted,
                                payload: UiActionPayload::default()
                                    .with_index(idx)
                                    .with_key(item.key.clone())
                                    .with_value(item.value.clone()),
                            });
                        }
                        let result = apply_select_action(
                            &mut self.state,
                            &self.model,
                            SelectAction::Confirm,
                        );
                        self.emit_selection_action(result, bus);
                        return EventResult::Handled;
                    }
                }
                if self.state.is_open {
                    let _ = apply_select_action(&mut self.state, &self.model, SelectAction::Close);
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
            UiRawEvent::MouseDrag { column, row } => {
                let Some(drag) = self.scroll_drag else {
                    return EventResult::Bubble;
                };
                let Some(content) = info.dropdown.content else {
                    self.scroll_drag = None;
                    return EventResult::Bubble;
                };
                let pane = popup_scroll_pane_state(
                    content,
                    self.model.max_value_width(),
                    self.model.len(),
                    self.state.scroll,
                );
                if let Some(offset) = drag_scroll_to_offset(content, &pane, drag, column, row) {
                    set_scroll(&mut self.state, &self.model, offset);
                    return EventResult::Handled;
                }
                EventResult::HandledClean
            }
            UiRawEvent::MouseUp { .. } => {
                if self.scroll_drag.take().is_some() {
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            _ => EventResult::Bubble,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> SelectBox<Id> {
    fn handle_dropdown_scrollbar_mouse_down(
        &mut self,
        info: &SelectRenderInfo,
        column: u16,
        row: u16,
    ) -> bool {
        let Some(content) = info.dropdown.content else {
            return false;
        };
        let pane = popup_scroll_pane_state(
            content,
            self.model.max_value_width(),
            self.model.len(),
            self.state.scroll,
        );
        if let Some(drag) = start_scroll_drag(content, &pane, column, row) {
            if let Some(offset) = drag_scroll_to_offset(content, &pane, drag, column, row) {
                set_scroll(&mut self.state, &self.model, offset);
            }
            self.scroll_drag = Some(drag);
            return true;
        }
        if let Some(hit) = scroll_arrow_hit(content, &pane, column, row) {
            let offset = match hit {
                crate::components::scroll_pane::ScrollArrowHit::LineUp => {
                    self.state.scroll.saturating_sub(1)
                }
                crate::components::scroll_pane::ScrollArrowHit::LineDown => {
                    self.state.scroll.saturating_add(1)
                }
                _ => self.state.scroll,
            };
            set_scroll(&mut self.state, &self.model, offset);
            return true;
        }
        if let Some(hit) = scroll_track_hit(content, &pane, column, row) {
            let page = self.state.max_dropdown_rows.max(1);
            let offset = match hit {
                ScrollTrackHit::PageUp => self.state.scroll.saturating_sub(page),
                ScrollTrackHit::PageDown => self.state.scroll.saturating_add(page),
                _ => self.state.scroll,
            };
            set_scroll(&mut self.state, &self.model, offset);
            return true;
        }
        false
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for SelectBox<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(resolved_theme.clone());
        let mut state = resolved.state.clone();
        if resolved.focused || resolved.hovered {
            state.text_style = state.text_style.fg(Color::LightCyan);
            let chevron_focus_colors = resolved_theme.fgbg_or_default("system.select.focus");
            state.chevron_style = Style::default()
                .fg(chevron_focus_colors.fg)
                .bg(chevron_focus_colors.bg);
            state.highlight_style = Style::default().bg(Color::LightCyan).fg(Color::Black);
        }
        let control_border =
            resolved
                .chrome
                .resolved_visual(&resolved_theme, resolved.focused, resolved.hovered);
        let mut overlay_border = resolved.overlay_border.clone();
        if resolved.focused || resolved.hovered {
            overlay_border.set_visual(
                overlay_border
                    .visual()
                    .clone()
                    .with_style(Style::default().fg(Color::LightCyan)),
            );
        }
        let render = measure_select_box(
            area,
            &resolved.model,
            &state,
            &control_border,
            &overlay_border,
            terminal_frame_area(area),
            resolved.chrome.border().title_text().unwrap_or(""),
        );
        let _ = draw_select_box(
            frame,
            area,
            &resolved.model,
            &state,
            &control_border,
            &overlay_border,
            resolved.chrome.border().title_text().unwrap_or(""),
        );
        if let Some(gradient) = ctx.horizontal_gradient {
            paint_horizontal_gradient_background(
                frame.buffer_mut(),
                render.control_outer,
                gradient,
                state.text_style.bg.unwrap_or(Color::Black),
            );
        }
    }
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

impl<Id: Clone + Eq + Hash + 'static> Component for SelectBox<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        let size = {
            let theme = self.theme_binding.resolve(&Theme::default());
            let border = self.chrome.resolved_visual(&theme, false, false);
            let desired_w = (self
                .model
                .max_value_width()
                .max(screen_width(&self.state.placeholder))
                + 4)
            .min(u16::MAX as usize) as u16;
            let width = self
                .state
                .control_width
                .unwrap_or(desired_w)
                .max(4)
                .saturating_add(self.state.padding.width_overhead())
                .saturating_add(border.width_overhead());
            let height = 1u16
                .saturating_add(self.state.padding.height_overhead())
                .saturating_add(border.height_overhead());
            self.size_constraint
                .apply_to(ComponentSize::new(width.max(1), height.max(1)))
        };
        crate::traits::SizeHint::fixed(size)
    }
}

impl<Id: Clone + Eq + Hash + 'static> SetValue for SelectBox<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        match value {
            ComponentValue::Numeric(index) => {
                if index < 0 {
                    return false;
                }
                let index = index as usize;
                if index >= self.model.len() {
                    return false;
                }
                self.state.selected_index = index;
                self.state.highlighted_index = index;
                clamp_state(&mut self.state, &self.model);
                true
            }
            ComponentValue::Text(text) => {
                let Some(index) = self
                    .model
                    .items
                    .iter()
                    .position(|item| item.key == text || item.value == text)
                else {
                    return false;
                };
                self.state.selected_index = index;
                self.state.highlighted_index = index;
                clamp_state(&mut self.state, &self.model);
                true
            }
            ComponentValue::Decimal(_) | ComponentValue::Multiple(_) => false,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for SelectBox<Id> {
    fn value(&self) -> ComponentValue {
        self.selected_item()
            .map(|item| ComponentValue::Text(item.value.clone()))
            .unwrap_or_else(|| ComponentValue::Text(self.state.placeholder.clone()))
    }
}

impl<Id: Clone + Eq + Hash + 'static> SelectBox<Id> {
    fn apply_theme_to_self(&mut self, theme: Theme) {
        let border = theme.fgbg_or_default(THEME_BORDER);
        let border_focus = theme.fgbg_or_default(THEME_BORDER_FOCUS);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let input_fg = theme.color_or_default("system.input.default.fg", normal.fg);
        let input_bg = theme.color_or_default("system.select.default.bg", normal.bg);
        let primary = theme.fgbg_or_default(THEME_PRIMARY);
        let border_kind =
            BorderType::from_theme_value(&theme.text_or_default(THEME_BORDER_TYPE, "rounded"));
        let overlay_border_kind = BorderType::from_theme_value(
            &theme.text_or_default("system.select.dropdown.border.type", "rounded"),
        );
        if !self.border_kind_override {
            self.chrome.set_border_type(border_kind);
        }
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
                .with_style(Style::default().fg(border_focus.fg))
                .with_theme(&theme),
        );
    }

    fn emit_selection_action(&mut self, result: SelectActionResult, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        if !result.changed {
            return;
        }
        let Some(selected_key) = result.selected_key else {
            return;
        };
        let Some(selected_value) = result.selected_value else {
            return;
        };
        bus.publish(UiAction::ComponentEvent {
            component: UiComponentType::Select,
            id: self.id.clone().into(),
            event: UiComponentEvent::Select,
            payload: UiActionPayload::default()
                .with_index(self.state.selected_index)
                .with_key(selected_key)
                .with_value(selected_value),
        });
    }
}
