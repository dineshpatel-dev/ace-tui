use crossterm::event::KeyCode;
use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Paragraph, Widget};

use crate::components::border::{BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::components::padding::{Padding, inset_rect};
use crate::components::scroll_pane::{
    ScrollActionKind, ScrollArrowHit, ScrollDragState, ScrollPaneState, ScrollTrackHit,
    build_scroll_action, build_scroll_action_step, compute_scrollbar_rects, drag_scroll_to_offset,
    draw_scroll_pane, scroll_action_offset, scroll_arrow_hit, scroll_corner_hit, scroll_track_hit,
    start_scroll_drag,
};
use crate::system::{EventBus, Id as CoreId, TooltipTarget};
use crate::text::screen_width;
use crate::themes::{
    THEME_BORDER, THEME_BORDER_FOCUS, THEME_BORDER_TYPE, THEME_NORMAL, THEME_PRIMARY,
    THEME_SECONDARY, Theme,
};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, ComponentVisuals, EventResult,
    Focusable, GetValue, HandleEvent, Identified, Render, RenderBuffer, SetValue, SizeConstraint,
    SizeHint, ThemeBinding, Themed, UiAction, UiRawEvent,
};

pub trait ListItemComponent: Component + Focusable + HandleEvent + RenderBuffer {}

impl<T: Component + Focusable + HandleEvent + RenderBuffer> ListItemComponent for T {}

#[derive(Clone, Debug)]
pub enum SelectionRender {
    Marker {
        selected: String,
        unselected: String,
    },
    HighlightRow,
}

impl Default for SelectionRender {
    fn default() -> Self {
        Self::Marker {
            selected: "> ".to_string(),
            unselected: "  ".to_string(),
        }
    }
}

#[derive(Clone)]
pub enum ListEntry {
    Text(String),
    Component(Rc<RefCell<dyn ListItemComponent>>),
}

#[derive(Clone)]
pub struct ListViewState {
    pub rows: Vec<ListEntry>,
    pub selected: Option<usize>,
    pub scroll: usize,
    pub x_scroll: usize,
    pub hovered_row: Option<usize>,
    pub padding: Padding,
    pub selection_render: SelectionRender,
}

#[derive(Clone, Default)]
struct ListMetricsCache {
    entry_heights: Vec<usize>,
    entry_starts: Vec<usize>,
    total_visual_rows: usize,
    max_content_width: usize,
    dirty: bool,
}

#[derive(Clone)]
pub struct ListView<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: ListViewState,
    visuals: ComponentVisuals,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    scroll_drag: Option<ScrollDragState>,
    theme_binding: ThemeBinding,
    border_type_override: bool,
    metrics_cache: RefCell<ListMetricsCache>,
}

const VIS_SELECTED_STYLE: &str = "selected_style";
const VIS_HOVERED_STYLE: &str = "hovered_style";

impl<Id: Clone + Eq + Hash + 'static> ListView<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: ListViewState {
                rows: Vec::new(),
                selected: None,
                scroll: 0,
                x_scroll: 0,
                hovered_row: None,
                padding: Padding::default(),
                selection_render: SelectionRender::default(),
            },
            visuals: {
                let mut visuals = ComponentVisuals::default();
                visuals.set_style(
                    VIS_SELECTED_STYLE,
                    Style::default().fg(Color::Black).bg(Color::LightGreen),
                );
                visuals.set_style(VIS_HOVERED_STYLE, Style::default().bg(Color::Indexed(18)));
                visuals
            },
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.list.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            scroll_drag: None,
            theme_binding: ThemeBinding::default(),
            border_type_override: false,
            metrics_cache: RefCell::new(ListMetricsCache {
                dirty: true,
                ..ListMetricsCache::default()
            }),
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

    pub fn with_rows(mut self, rows: Vec<String>) -> Self {
        self.state.rows = rows.into_iter().map(ListEntry::Text).collect();
        self.invalidate_metrics_cache();
        self
    }

    pub fn with_entries(mut self, rows: Vec<ListEntry>) -> Self {
        self.state.rows = rows;
        self.invalidate_metrics_cache();
        self
    }

    pub fn set_entries(&mut self, rows: Vec<ListEntry>) {
        self.state.rows = rows;
        self.invalidate_metrics_cache();
        if let Some(selected) = self.state.selected
            && selected >= self.state.rows.len()
        {
            self.state.selected = self.state.rows.len().checked_sub(1);
        }
        self.sync_component_focus();
    }

    pub fn with_selected(mut self, selected: Option<usize>) -> Self {
        self.state.selected = selected;
        self
    }

    pub fn with_selection_render(mut self, selection_render: SelectionRender) -> Self {
        self.state.selection_render = selection_render;
        self.invalidate_metrics_cache();
        self
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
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
            self.border_type_override = true;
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

    pub fn with_size(mut self, width: Option<u16>, height: Option<u16>) -> Self {
        self.size_constraint = SizeConstraint::new(width, height);
        self
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.state.selected
    }

    pub fn tooltip_at(
        &self,
        area: ratatui::layout::Rect,
        column: u16,
        row: u16,
    ) -> Option<TooltipTarget<Id>> {
        let border = self.chrome.visual().clone();
        let metrics = self.metrics();
        let index = list_row_index_from_point(area, &self.state, &border, &metrics, column, row)?;
        let entry_area = entry_body_area(area, &self.state, &border, &metrics, index)?;
        let text = match self.state.rows.get(index)? {
            ListEntry::Text(text) => text.clone(),
            ListEntry::Component(_) => return None,
        };
        Some(TooltipTarget {
            id: self.id.clone(),
            text,
            area: entry_area,
            delay_ms: None,
            item_id: None,
            row: Some(index),
            column: None,
        })
    }

    fn invalidate_metrics_cache(&self) {
        self.metrics_cache.borrow_mut().dirty = true;
    }

    fn metrics(&self) -> ListMetricsCache {
        if !self.metrics_cache.borrow().dirty {
            return self.metrics_cache.borrow().clone();
        }

        let marker = marker_width(&self.state.selection_render);
        let mut entry_heights = Vec::with_capacity(self.state.rows.len());
        let mut entry_starts = Vec::with_capacity(self.state.rows.len());
        let mut offset = 0usize;
        let mut max_content_width = 0usize;

        for entry in &self.state.rows {
            entry_starts.push(offset);
            let height = match entry {
                ListEntry::Text(_) => 1,
                ListEntry::Component(component) => {
                    component.borrow().size_hint().preferred.height.max(1) as usize
                }
            };
            let width = match entry {
                ListEntry::Text(text) => screen_width(text),
                ListEntry::Component(component) => {
                    component.borrow().size_hint().preferred.width as usize
                }
            };
            max_content_width = max_content_width.max(marker.saturating_add(width));
            entry_heights.push(height);
            offset = offset.saturating_add(height);
        }

        let next = ListMetricsCache {
            entry_heights,
            entry_starts,
            total_visual_rows: offset,
            max_content_width,
            dirty: false,
        };
        *self.metrics_cache.borrow_mut() = next.clone();
        next
    }
}

fn draw_list_view(
    frame: &mut Frame,
    area: ratatui::layout::Rect,
    state: &ListViewState,
    visuals: &ComponentVisuals,
    theme: &Theme,
    border: &BorderStyle,
    title: &str,
    focused: bool,
    metrics: &ListMetricsCache,
) {
    let outer = inset_rect(area, state.padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return;
    }

    let Some(content) = border
        .content_area(outer)
        .map(|inner| inset_rect(inner, state.padding.padding))
    else {
        let _ = border.render(frame, outer);
        return;
    };
    if content.width == 0 || content.height == 0 {
        let _ = border.render(frame, outer);
        return;
    }

    let marker_width = marker_width(&state.selection_render);
    let pane = list_scroll_pane_state(state, metrics, marker_width)
        .with_window_size(content.height as usize, content.width as usize)
        .with_theme(theme, focused);

    let (start, end) = pane.visible_range();
    let rows_status = format!(
        "{}/{}",
        if state.rows.is_empty() {
            "0-0".to_string()
        } else {
            let start_entry = entry_index_at_visual_row(metrics, start).unwrap_or(0) + 1;
            let end_entry = entry_index_at_visual_row(metrics, end.saturating_sub(1))
                .map(|idx| idx + 1)
                .unwrap_or(0);
            format!("{start_entry}-{end_entry}")
        },
        state.rows.len()
    );
    if border.has_border() {
        let titled_border = border.clone().with_title(compose_title_line(
            title,
            &rows_status,
            outer.width.saturating_sub(2) as usize,
        ));
        let _ = titled_border.render(frame, outer);
    } else {
        let _ = border.render(frame, outer);
    }

    draw_scroll_pane(
        frame,
        content,
        &pane,
        |frame, content_area, (start, end), x_range| {
            let x_width = x_range.1.saturating_sub(x_range.0);
            let mut cursor_y = content_area.y;
            for (index, entry) in state.rows.iter().enumerate() {
                let entry_start = visual_row_start(metrics, index);
                let entry_height = metrics.entry_heights[index];
                let entry_end = entry_start.saturating_add(entry_height);
                if entry_end <= start || entry_start >= end {
                    continue;
                }

                let visible_start = entry_start.max(start);
                let visible_end = entry_end.min(end);
                let visible_height = visible_end.saturating_sub(visible_start) as u16;
                let entry_area = ratatui::layout::Rect::new(
                    content_area.x,
                    cursor_y,
                    content_area.width,
                    visible_height,
                );
                let is_selected = Some(index) == state.selected;
                if is_selected && matches!(state.selection_render, SelectionRender::HighlightRow) {
                    frame.render_widget(
                        Paragraph::new("")
                            .style(visuals.style(VIS_SELECTED_STYLE).unwrap_or_default()),
                        entry_area,
                    );
                } else if state.hovered_row == Some(index) {
                    frame.render_widget(
                        Paragraph::new("")
                            .style(visuals.style(VIS_HOVERED_STYLE).unwrap_or_default()),
                        entry_area,
                    );
                }

                let marker = marker_for(&state.selection_render, is_selected);
                let marker_area = ratatui::layout::Rect::new(
                    entry_area.x,
                    entry_area.y,
                    marker_width.min(entry_area.width as usize) as u16,
                    entry_area.height,
                );
                let body_area = ratatui::layout::Rect::new(
                    entry_area.x.saturating_add(marker_area.width),
                    entry_area.y,
                    entry_area.width.saturating_sub(marker_area.width),
                    entry_area.height,
                );

                if marker_area.width > 0 {
                    frame.render_widget(Paragraph::new(marker.clone()), marker_area);
                }

                match entry {
                    ListEntry::Text(row) => {
                        let visible = slice_display(row, x_range.0, x_width);
                        frame.render_widget(Paragraph::new(visible), body_area);
                    }
                    ListEntry::Component(component) => {
                        render_component_entry_row(
                            frame.buffer_mut(),
                            entry_area,
                            marker_area,
                            body_area,
                            component,
                            marker.as_str(),
                            x_range,
                        );
                    }
                }

                cursor_y = cursor_y.saturating_add(visible_height);
            }
        },
    );
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for ListView<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for ListView<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for ListView<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        self.sync_component_focus();
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> HandleEvent for ListView<Id> {
    fn handle_event(
        &mut self,
        area: ratatui::layout::Rect,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        match event {
            UiRawEvent::Activate => {
                if !self.focused {
                    return EventResult::Bubble;
                }
                self.dispatch_to_selected_component(area, event, bus)
            }
            UiRawEvent::KeyPress(key) => {
                if !self.focused {
                    return EventResult::Bubble;
                }
                let child_result =
                    self.dispatch_to_selected_component(area, UiRawEvent::KeyPress(key), bus);
                if child_result != EventResult::Bubble {
                    return child_result;
                }
                match key.code {
                    KeyCode::Up => self.handle_event(area, UiRawEvent::MoveUp, bus),
                    KeyCode::Down => self.handle_event(area, UiRawEvent::MoveDown, bus),
                    _ => EventResult::Bubble,
                }
            }
            UiRawEvent::MoveUp => {
                if !self.focused || self.state.rows.is_empty() {
                    return EventResult::Bubble;
                }
                let current = self.state.selected.unwrap_or(0);
                self.set_selected(Some(current.saturating_sub(1)), bus);
                EventResult::Handled
            }
            UiRawEvent::MoveDown => {
                if !self.focused || self.state.rows.is_empty() {
                    return EventResult::Bubble;
                }
                let current = self.state.selected.unwrap_or(0);
                self.set_selected(
                    Some((current + 1).min(self.state.rows.len().saturating_sub(1))),
                    bus,
                );
                EventResult::Handled
            }
            UiRawEvent::ScrollUp { .. } => {
                let marker_width = marker_width(&self.state.selection_render);
                let metrics = self.metrics();
                let pane = list_scroll_pane_state(&self.state, &metrics, marker_width);
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Up,
                    3,
                ));
                self.state.scroll = self.state.scroll.saturating_sub(3);
                EventResult::Handled
            }
            UiRawEvent::ScrollDown { .. } => {
                let marker_width = marker_width(&self.state.selection_render);
                let metrics = self.metrics();
                let pane = list_scroll_pane_state(&self.state, &metrics, marker_width);
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Down,
                    3,
                ));
                self.state.scroll = self.state.scroll.saturating_add(3);
                EventResult::Handled
            }
            UiRawEvent::ScrollLeft { .. } => {
                let marker_width = marker_width(&self.state.selection_render);
                let metrics = self.metrics();
                let pane = list_scroll_pane_state(&self.state, &metrics, marker_width);
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Left,
                    3,
                ));
                self.state.x_scroll = self.state.x_scroll.saturating_sub(3);
                EventResult::Handled
            }
            UiRawEvent::ScrollRight { .. } => {
                let marker_width = marker_width(&self.state.selection_render);
                let metrics = self.metrics();
                let pane = list_scroll_pane_state(&self.state, &metrics, marker_width);
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Right,
                    3,
                ));
                self.state.x_scroll = self.state.x_scroll.saturating_add(3);
                EventResult::Handled
            }
            UiRawEvent::MouseDown { column, row } => {
                let border = self.chrome.visual().clone();
                if let Some(content) = list_content_area(area, &self.state, &border) {
                    let marker_width = marker_width(&self.state.selection_render);
                    let metrics = self.metrics();
                    let pane = list_scroll_pane_state(&self.state, &metrics, marker_width)
                        .with_window_size(content.height as usize, content.width as usize);
                    if scroll_corner_hit(content, &pane, column, row) {
                        bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Down));
                        bus.publish(build_scroll_action(
                            &self.id,
                            &pane,
                            ScrollActionKind::Right,
                        ));
                        return EventResult::Handled;
                    }

                    if let Some(drag) = start_scroll_drag(content, &pane, column, row) {
                        bus.publish(build_scroll_action(
                            &self.id,
                            &pane,
                            ScrollActionKind::DragStart(match drag.target {
                                crate::components::scroll_pane::ScrollThumbHit::Vertical => {
                                    crate::traits::ScrollAxis::Vertical
                                }
                                crate::components::scroll_pane::ScrollThumbHit::Horizontal => {
                                    crate::traits::ScrollAxis::Horizontal
                                }
                            }),
                        ));
                        if let Some(offset) =
                            drag_scroll_to_offset(content, &pane, drag, column, row)
                        {
                            match drag.target {
                                crate::components::scroll_pane::ScrollThumbHit::Vertical => {
                                    let mut next = pane.clone();
                                    next.offset = offset;
                                    bus.publish(build_scroll_action(
                                        &self.id,
                                        &next,
                                        ScrollActionKind::Dragged(
                                            crate::traits::ScrollAxis::Vertical,
                                        ),
                                    ));
                                    self.state.scroll = offset;
                                }
                                crate::components::scroll_pane::ScrollThumbHit::Horizontal => {
                                    let mut next = pane.clone();
                                    next.x_offset = offset;
                                    bus.publish(build_scroll_action(
                                        &self.id,
                                        &next,
                                        ScrollActionKind::Dragged(
                                            crate::traits::ScrollAxis::Horizontal,
                                        ),
                                    ));
                                    self.state.x_scroll = offset;
                                }
                            }
                        }
                        self.scroll_drag = Some(drag);
                        return EventResult::Handled;
                    }

                    if let Some(hit) = scroll_arrow_hit(content, &pane, column, row) {
                        bus.publish(build_scroll_action(
                            &self.id,
                            &pane,
                            match hit {
                                ScrollArrowHit::LineUp => ScrollActionKind::Up,
                                ScrollArrowHit::LineDown => ScrollActionKind::Down,
                                ScrollArrowHit::ColLeft => ScrollActionKind::Left,
                                ScrollArrowHit::ColRight => ScrollActionKind::Right,
                            },
                        ));
                        match hit {
                            ScrollArrowHit::LineUp => {
                                self.state.scroll = self.state.scroll.saturating_sub(1);
                            }
                            ScrollArrowHit::LineDown => {
                                self.state.scroll = self.state.scroll.saturating_add(1);
                            }
                            ScrollArrowHit::ColLeft => {
                                self.state.x_scroll = self.state.x_scroll.saturating_sub(1);
                            }
                            ScrollArrowHit::ColRight => {
                                self.state.x_scroll = self.state.x_scroll.saturating_add(1);
                            }
                        }
                        return EventResult::Handled;
                    }
                    if let Some(hit) = scroll_track_hit(content, &pane, column, row) {
                        bus.publish(build_scroll_action(
                            &self.id,
                            &pane,
                            match hit {
                                ScrollTrackHit::PageUp => ScrollActionKind::PageUp,
                                ScrollTrackHit::PageDown => ScrollActionKind::PageDown,
                                ScrollTrackHit::PageLeft => ScrollActionKind::PageLeft,
                                ScrollTrackHit::PageRight => ScrollActionKind::PageRight,
                            },
                        ));
                        match hit {
                            ScrollTrackHit::PageUp => {
                                self.state.scroll =
                                    self.state.scroll.saturating_sub(content.height as usize);
                            }
                            ScrollTrackHit::PageDown => {
                                self.state.scroll =
                                    self.state.scroll.saturating_add(content.height as usize);
                            }
                            ScrollTrackHit::PageLeft => {
                                self.state.x_scroll =
                                    self.state.x_scroll.saturating_sub(content.width as usize);
                            }
                            ScrollTrackHit::PageRight => {
                                self.state.x_scroll =
                                    self.state.x_scroll.saturating_add(content.width as usize);
                            }
                        }
                        return EventResult::Handled;
                    }
                }

                let border = self.chrome.visual().clone();
                let metrics = self.metrics();
                if let Some(index) =
                    list_row_index_from_point(area, &self.state, &border, &metrics, column, row)
                {
                    self.set_selected(Some(index), bus);
                    if let Some(body_area) =
                        entry_body_area(area, &self.state, &border, &metrics, index)
                        && let ListEntry::Component(component) = &self.state.rows[index]
                    {
                        let child_result = component.borrow_mut().handle_event(
                            body_area,
                            UiRawEvent::MouseDown { column, row },
                            bus,
                        );
                        if child_result != EventResult::Bubble {
                            return child_result;
                        }
                    }
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseDrag { column, row } => {
                let Some(drag) = self.scroll_drag else {
                    return EventResult::Bubble;
                };
                let border = self.chrome.visual().clone();
                let Some(content) = list_content_area(area, &self.state, &border) else {
                    return EventResult::Bubble;
                };
                let marker_width = marker_width(&self.state.selection_render);
                let metrics = self.metrics();
                let pane = list_scroll_pane_state(&self.state, &metrics, marker_width)
                    .with_window_size(content.height as usize, content.width as usize);
                if let Some(offset) = drag_scroll_to_offset(content, &pane, drag, column, row) {
                    match drag.target {
                        crate::components::scroll_pane::ScrollThumbHit::Vertical => {
                            let mut next = pane.clone();
                            next.offset = offset;
                            bus.publish(build_scroll_action(
                                &self.id,
                                &next,
                                ScrollActionKind::Dragged(crate::traits::ScrollAxis::Vertical),
                            ));
                            self.state.scroll = offset;
                        }
                        crate::components::scroll_pane::ScrollThumbHit::Horizontal => {
                            let mut next = pane.clone();
                            next.x_offset = offset;
                            bus.publish(build_scroll_action(
                                &self.id,
                                &next,
                                ScrollActionKind::Dragged(crate::traits::ScrollAxis::Horizontal),
                            ));
                            self.state.x_scroll = offset;
                        }
                    }
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseUp { .. } => {
                if let Some(drag) = self.scroll_drag {
                    let marker_width = marker_width(&self.state.selection_render);
                    let metrics = self.metrics();
                    let pane = list_scroll_pane_state(&self.state, &metrics, marker_width);
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        ScrollActionKind::DragEnd(match drag.target {
                            crate::components::scroll_pane::ScrollThumbHit::Vertical => {
                                crate::traits::ScrollAxis::Vertical
                            }
                            crate::components::scroll_pane::ScrollThumbHit::Horizontal => {
                                crate::traits::ScrollAxis::Horizontal
                            }
                        }),
                    ));
                }
                self.scroll_drag = None;
                EventResult::Bubble
            }
            UiRawEvent::MouseMove { column, row } => {
                let border = self.chrome.visual().clone();
                let metrics = self.metrics();
                self.state.hovered_row =
                    list_row_index_from_point(area, &self.state, &border, &metrics, column, row);
                if self.state.hovered_row.is_some() {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            _ => EventResult::Bubble,
        }
    }

    fn handle_action(&mut self, action: &crate::traits::UiAction) {
        let id = self.id.clone().into();
        if let Some((axis, value)) = scroll_action_offset(action, &id) {
            match axis {
                crate::traits::ScrollAxis::Vertical => self.state.scroll = value,
                crate::traits::ScrollAxis::Horizontal => self.state.x_scroll = value,
            }
        }
    }

    fn drain_actions(&mut self) -> Vec<crate::traits::UiAction> {
        let mut actions = Vec::new();
        for entry in &self.state.rows {
            if let ListEntry::Component(component) = entry {
                actions.extend(component.borrow_mut().drain_actions());
            }
        }
        actions
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for ListView<Id> {
    fn render_with_context(
        &self,
        frame: &mut Frame<'_>,
        area: ratatui::layout::Rect,
        ctx: &ComponentContext,
    ) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(resolved_theme.clone());
        let state = resolved.state.clone();
        let metrics = resolved.metrics();
        let border = resolved
            .chrome
            .resolved_visual(&resolved_theme, resolved.focused, false);
        let title = resolved.chrome.border().title_text().unwrap_or("");
        draw_list_view(
            frame,
            area,
            &state,
            &self.visuals,
            &resolved_theme,
            &border,
            title,
            self.focused,
            &metrics,
        );
    }
}

impl<Id: Clone + Eq + Hash + 'static> ListView<Id> {
    fn set_selected(&mut self, selected: Option<usize>, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        if self.state.selected == selected {
            return;
        }
        self.state.selected = selected;
        self.sync_component_focus();
        bus.publish(UiAction::ListSelectionChanged {
            id: self.id.clone().into(),
            selected,
        });
    }

    fn dispatch_to_selected_component(
        &mut self,
        area: ratatui::layout::Rect,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        let Some(index) = self.state.selected else {
            return EventResult::Bubble;
        };
        let border = self.chrome.visual().clone();
        let metrics = self.metrics();
        let Some(body_area) = entry_body_area(area, &self.state, &border, &metrics, index) else {
            return EventResult::Bubble;
        };
        let Some(ListEntry::Component(component)) = self.state.rows.get(index) else {
            return EventResult::Bubble;
        };
        component.borrow_mut().handle_event(body_area, event, bus)
    }

    fn sync_component_focus(&mut self) {
        for (index, entry) in self.state.rows.iter().enumerate() {
            if let ListEntry::Component(component) = entry {
                component
                    .borrow_mut()
                    .set_focused(self.focused && self.state.selected == Some(index));
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for ListView<Id> {
    fn size_hint(&self) -> SizeHint {
        let marker = marker_width(&self.state.selection_render);
        let metrics = self.metrics();
        let row_width = metrics.max_content_width.min(u16::MAX as usize) as u16;
        let row_height = total_visual_rows(&metrics).min(u16::MAX as usize) as u16;
        let border = self.chrome.visual();
        let min_height = 1u16.saturating_add(border.height_overhead());
        let preferred = self.size_constraint.apply_to(ComponentSize::new(
            row_width
                .saturating_add(self.state.padding.width_overhead())
                .saturating_add(border.width_overhead()),
            row_height
                .saturating_add(self.state.padding.height_overhead())
                .saturating_add(border.height_overhead())
                .max(min_height),
        ));
        let min = self.size_constraint.apply_to(ComponentSize::new(
            (marker as u16)
                .saturating_add(self.state.padding.width_overhead())
                .saturating_add(border.width_overhead())
                .saturating_add(1),
            min_height.saturating_add(self.state.padding.height_overhead()),
        ));
        SizeHint::new(min, preferred, None)
    }
}

impl<Id: Clone + Eq + Hash + 'static> SetValue for ListView<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        match value {
            ComponentValue::Numeric(index) => {
                if index < 0 {
                    return false;
                }
                let index = index as usize;
                if index >= self.state.rows.len() {
                    return false;
                }
                self.state.selected = Some(index);
                self.sync_component_focus();
                true
            }
            ComponentValue::Text(text) => {
                let Some(index) = self.state.rows.iter().position(|entry| match entry {
                    ListEntry::Text(row) => row == &text,
                    ListEntry::Component(_) => false,
                }) else {
                    return false;
                };
                self.state.selected = Some(index);
                self.sync_component_focus();
                true
            }
            ComponentValue::Decimal(_) | ComponentValue::Multiple(_) => false,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for ListView<Id> {
    fn value(&self) -> ComponentValue {
        match self
            .state
            .selected
            .and_then(|index| self.state.rows.get(index))
        {
            Some(ListEntry::Text(text)) => ComponentValue::Text(text.clone()),
            Some(ListEntry::Component(_)) => {
                ComponentValue::Numeric(self.state.selected.unwrap_or_default() as i64)
            }
            None => ComponentValue::Numeric(-1),
        }
    }
}

fn marker_width(selection_render: &SelectionRender) -> usize {
    match selection_render {
        SelectionRender::Marker {
            selected,
            unselected,
        } => screen_width(selected).max(screen_width(unselected)),
        SelectionRender::HighlightRow => 0,
    }
}

impl<Id: Clone + Eq + Hash + 'static> ListView<Id> {
    fn apply_theme_to_self(&mut self, theme: Theme) {
        let border = theme.fgbg_or_default(THEME_BORDER);
        let border_focus = theme.fgbg_or_default(THEME_BORDER_FOCUS);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let primary = theme.fgbg_or_default(THEME_PRIMARY);
        let secondary = theme.fgbg_or_default(THEME_SECONDARY);
        if !self.border_type_override {
            self.chrome.set_border_type(BorderType::from_theme_value(
                &theme.text_or_default(THEME_BORDER_TYPE, "rounded"),
            ));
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
        self.visuals.set_style(
            VIS_SELECTED_STYLE,
            Style::default().fg(primary.fg).bg(primary.bg),
        );
        self.visuals.set_style(
            VIS_HOVERED_STYLE,
            Style::default().fg(normal.fg).bg(secondary.bg),
        );
    }
}

fn marker_for(selection_render: &SelectionRender, is_selected: bool) -> String {
    match selection_render {
        SelectionRender::Marker {
            selected,
            unselected,
        } => {
            if is_selected {
                selected.clone()
            } else {
                unselected.clone()
            }
        }
        SelectionRender::HighlightRow => String::new(),
    }
}

fn slice_display(s: &str, start: usize, width: usize) -> String {
    s.chars().skip(start).take(width).collect()
}

fn total_visual_rows(metrics: &ListMetricsCache) -> usize {
    metrics.total_visual_rows
}

fn visual_row_start(metrics: &ListMetricsCache, entry_index: usize) -> usize {
    metrics.entry_starts.get(entry_index).copied().unwrap_or(0)
}

fn entry_index_at_visual_row(metrics: &ListMetricsCache, visual_row: usize) -> Option<usize> {
    if metrics.entry_starts.is_empty() {
        return None;
    }
    match metrics.entry_starts.binary_search(&visual_row) {
        Ok(index) => Some(index),
        Err(next_index) => next_index.checked_sub(1).filter(|&index| {
            visual_row < metrics.entry_starts[index].saturating_add(metrics.entry_heights[index])
        }),
    }
}

fn compose_title_line(left: &str, right: &str, width: usize) -> String {
    let left_len = screen_width(left);
    let right_len = screen_width(right);
    if width <= left_len + 1 + right_len {
        return format!("{left} {right}");
    }
    let gap = width - left_len - right_len;
    format!("{left}{}{right}", "\u{2500}".repeat(gap))
}

fn list_row_index_from_point(
    area: ratatui::layout::Rect,
    state: &ListViewState,
    border: &BorderStyle,
    metrics: &ListMetricsCache,
    x: u16,
    y: u16,
) -> Option<usize> {
    let outer = inset_rect(area, state.padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return None;
    }
    let content = inset_rect(border.content_area(outer)?, state.padding.padding);
    if content.width == 0 || content.height == 0 {
        return None;
    }
    let marker_width = marker_width(&state.selection_render);
    let pane = list_scroll_pane_state(state, metrics, marker_width)
        .with_window_size(content.height as usize, content.width as usize);
    let rects = compute_scrollbar_rects(content, &pane);
    let content_w = rects
        .vertical
        .map(|v| v.x.saturating_sub(content.x))
        .unwrap_or(content.width);
    let content_h = rects
        .horizontal
        .map(|h| h.y.saturating_sub(content.y))
        .unwrap_or(content.height);
    if content_w == 0 || content_h == 0 {
        return None;
    }
    if x < content.x || x >= content.x + content_w || y < content.y || y >= content.y + content_h {
        return None;
    }
    let row = (y - content.y) as usize;
    let effective = pane.with_window_size(content_h as usize, content_w as usize);
    let visual_row = effective.visible_range().0.saturating_add(row);
    entry_index_at_visual_row(metrics, visual_row)
}

fn entry_body_area(
    area: ratatui::layout::Rect,
    state: &ListViewState,
    border: &BorderStyle,
    metrics: &ListMetricsCache,
    entry_index: usize,
) -> Option<ratatui::layout::Rect> {
    let outer = inset_rect(area, state.padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return None;
    }
    let content = inset_rect(border.content_area(outer)?, state.padding.padding);
    if content.width == 0 || content.height == 0 {
        return None;
    }
    let marker_w = marker_width(&state.selection_render) as u16;
    let start = visual_row_start(metrics, entry_index) as u16;
    let height = metrics.entry_heights.get(entry_index).copied().unwrap_or(0) as u16;
    if height == 0 {
        return None;
    }
    let entry_area = ratatui::layout::Rect::new(
        content.x,
        content.y.saturating_add(start),
        content.width,
        height.min(content.height.saturating_sub(start)),
    );
    Some(ratatui::layout::Rect::new(
        entry_area.x.saturating_add(marker_w.min(entry_area.width)),
        entry_area.y,
        entry_area
            .width
            .saturating_sub(marker_w.min(entry_area.width)),
        entry_area.height,
    ))
}

fn list_scroll_pane_state(
    state: &ListViewState,
    metrics: &ListMetricsCache,
    marker_width: usize,
) -> ScrollPaneState {
    ScrollPaneState {
        offset: state.scroll,
        total_items: total_visual_rows(metrics),
        window_items: 0,
        x_offset: state.x_scroll,
        total_cols: metrics.max_content_width.max(marker_width),
        window_cols: 0,
        rail_style: Style::default(),
        thumb_style: Style::default().add_modifier(Modifier::BOLD),
        show_scrollbar: true,
        show_horizontal_scrollbar: true,
        vertical_arrow_up: "\u{25B2}".to_string(),
        vertical_arrow_down: "\u{25BC}".to_string(),
        vertical_track: ":".to_string(),
        vertical_thumb: "\u{2590}".to_string(),
        horizontal_arrow_left: "\u{25C4}".to_string(),
        horizontal_arrow_right: "\u{25BA}".to_string(),
        horizontal_track: "\u{2500}".to_string(),
        horizontal_thumb: "\u{2584}".to_string(),
        corner_glyph: "\u{2518}".to_string(),
    }
}

fn list_content_area(
    area: ratatui::layout::Rect,
    state: &ListViewState,
    border: &BorderStyle,
) -> Option<ratatui::layout::Rect> {
    let outer = inset_rect(area, state.padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return None;
    }
    let content = inset_rect(border.content_area(outer)?, state.padding.padding);
    if content.width == 0 || content.height == 0 {
        None
    } else {
        Some(content)
    }
}

fn render_component_entry_row(
    target: &mut Buffer,
    entry_area: ratatui::layout::Rect,
    marker_area: ratatui::layout::Rect,
    body_area: ratatui::layout::Rect,
    component: &Rc<RefCell<dyn ListItemComponent>>,
    marker: &str,
    x_range: (usize, usize),
) {
    if entry_area.width == 0 || entry_area.height == 0 {
        return;
    }

    let logical_width = marker_area
        .width
        .saturating_add(component.borrow().size_hint().preferred.width);
    let mut row_buffer = Buffer::empty(ratatui::layout::Rect::new(
        0,
        0,
        logical_width,
        entry_area.height,
    ));

    if marker_area.width > 0 {
        let marker_buf_area =
            ratatui::layout::Rect::new(0, 0, marker_area.width, marker_area.height);
        Paragraph::new(marker.to_string()).render(marker_buf_area, &mut row_buffer);
    }

    let body_buf_area = ratatui::layout::Rect::new(
        marker_area.width,
        0,
        logical_width.saturating_sub(marker_area.width),
        body_area.height,
    );
    component
        .borrow()
        .render_buffer(body_buf_area, &mut row_buffer);

    blit_row_slice(target, entry_area, &row_buffer, x_range.0, x_range.1);
}

fn blit_row_slice(
    target: &mut Buffer,
    target_area: ratatui::layout::Rect,
    row_buffer: &Buffer,
    viewport_start: usize,
    viewport_end: usize,
) {
    let slice_width = viewport_end.saturating_sub(viewport_start);
    for local_y in 0..target_area.height {
        for local_x in 0..slice_width.min(target_area.width as usize) {
            let src_x = viewport_start.saturating_add(local_x) as u16;
            let src_y = local_y;
            let dst_x = target_area.x.saturating_add(local_x as u16);
            let dst_y = target_area.y.saturating_add(local_y);
            if let Some(cell) = row_buffer.cell((src_x, src_y)).cloned()
                && let Some(dst) = target.cell_mut((dst_x, dst_y))
            {
                *dst = cell;
            }
        }
    }
}
