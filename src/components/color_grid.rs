use std::hash::Hash;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::components::border::{BorderStyle, BorderType, ControlChrome};
use crate::components::scroll_pane::{
    ScrollActionKind, ScrollArrowHit, ScrollDragState, ScrollPaneState, ScrollThumbHit,
    ScrollTrackHit, build_scroll_action, build_scroll_action_step, drag_scroll_to_offset,
    draw_scroll_pane, scroll_action_offset, scroll_arrow_hit, scroll_corner_hit, scroll_track_hit,
    start_scroll_drag,
};
use crate::system::EventBus;
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, SetValue, SizeConstraint, Themed, UiAction, UiRawEvent,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ColorCell {
    pub label: String,
    pub color: Color,
}

impl ColorCell {
    pub fn new(label: impl Into<String>, color: Color) -> Self {
        Self {
            label: label.into(),
            color,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ColorGrid<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    chrome: ControlChrome<Id>,
    cells: Vec<ColorCell>,
    columns: usize,
    y_offset: usize,
    focused: bool,
    hovered_index: Option<usize>,
    selected_index: Option<usize>,
    scroll_drag: Option<ScrollDragState>,
    size_constraint: SizeConstraint,
}

impl<Id: Clone + Eq + Hash + 'static> ColorGrid<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.colorgrid.border"),
            cells: default_gradient_colors(48, 18),
            columns: 48,
            y_offset: 0,
            focused: false,
            hovered_index: None,
            selected_index: None,
            scroll_drag: None,
            size_constraint: SizeConstraint::default(),
        }
    }

    pub fn with_cells(mut self, cells: Vec<ColorCell>) -> Self {
        self.cells = cells;
        self.clamp_selection();
        self
    }

    pub fn with_columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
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

    pub fn set_selected_index(&mut self, selected_index: Option<usize>) {
        self.selected_index = selected_index.filter(|index| *index < self.cells.len());
    }

    fn clamp_selection(&mut self) {
        if self
            .selected_index
            .is_some_and(|index| index >= self.cells.len())
        {
            self.selected_index = None;
        }
    }

    fn rows(&self) -> usize {
        self.cells.len().div_ceil(self.columns.max(1))
    }

    fn cell_width(&self) -> usize {
        1
    }

    fn scroll_state(&self) -> ScrollPaneState {
        ScrollPaneState {
            offset: self.y_offset,
            total_items: self.rows(),
            window_items: 0,
            x_offset: 0,
            total_cols: self.columns * self.cell_width(),
            window_cols: 0,
            rail_style: Style::default().fg(Color::DarkGray),
            thumb_style: Style::default().fg(Color::LightCyan),
            show_scrollbar: true,
            show_horizontal_scrollbar: false,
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

    fn select_at(&mut self, area: Rect, column: u16, row: u16, bus: &mut EventBus) -> bool
    where
        Id: Into<crate::system::Id>,
    {
        let Some(index) = self.cell_index_at(area, column, row) else {
            return false;
        };
        self.selected_index = Some(index);
        let cell = &self.cells[index];
        bus.publish(UiAction::ColorSelected {
            id: self.id.clone().into(),
            index,
            color: cell.color,
        });
        true
    }

    fn cell_index_at(&self, area: Rect, column: u16, row: u16) -> Option<usize> {
        let Some(area) = self
            .chrome
            .border()
            .content_area(area, self.chrome.visual())
        else {
            return None;
        };
        let pane = self
            .scroll_state()
            .with_window_size(area.height as usize, area.width as usize);
        let rects = crate::components::scroll_pane::compute_scrollbar_rects(area, &pane);
        let content_w = area
            .width
            .saturating_sub(if rects.vertical.is_some() { 1 } else { 0 });
        let content_h = area
            .height
            .saturating_sub(if rects.horizontal.is_some() { 1 } else { 0 });
        if column < area.x || column >= area.x.saturating_add(content_w) {
            return None;
        }
        if row < area.y || row >= area.y.saturating_add(content_h) {
            return None;
        }
        let local_row = row.saturating_sub(area.y) as usize + pane.clamped_offset();
        let local_x = column.saturating_sub(area.x) as usize;
        let stride = self.cell_width();
        let column_index = local_x / stride;
        if column_index >= self.columns {
            return None;
        }
        let index = local_row * self.columns + column_index;
        (index < self.cells.len()).then_some(index)
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for ColorGrid<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for ColorGrid<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for ColorGrid<Id> {}

impl<Id> HandleEvent for ColorGrid<Id>
where
    Id: Clone + Eq + Hash + 'static + Into<crate::system::Id>,
{
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        match event {
            UiRawEvent::KeyPress(key) if self.focused => match key.code {
                KeyCode::Up => {
                    self.y_offset = self.y_offset.saturating_sub(1);
                    EventResult::Handled
                }
                KeyCode::Down => {
                    self.y_offset = self.y_offset.saturating_add(1);
                    EventResult::Handled
                }
                KeyCode::Left => {
                    if let Some(selected) = self.selected_index {
                        self.selected_index = Some(selected.saturating_sub(1));
                    }
                    EventResult::Handled
                }
                KeyCode::Right => {
                    if let Some(selected) = self.selected_index {
                        let next = selected
                            .saturating_add(1)
                            .min(self.cells.len().saturating_sub(1));
                        self.selected_index = Some(next);
                    } else if !self.cells.is_empty() {
                        self.selected_index = Some(0);
                    }
                    EventResult::Handled
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    if let Some(selected) = self.selected_index {
                        let cell = &self.cells[selected];
                        bus.publish(UiAction::ColorSelected {
                            id: self.id.clone().into(),
                            index: selected,
                            color: cell.color,
                        });
                        EventResult::Handled
                    } else {
                        EventResult::Bubble
                    }
                }
                _ => EventResult::Bubble,
            },
            UiRawEvent::ScrollUp { .. } => {
                let pane = self.scroll_state();
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Up,
                    3,
                ));
                self.y_offset = self.y_offset.saturating_sub(3);
                EventResult::Handled
            }
            UiRawEvent::ScrollDown { .. } => {
                let pane = self.scroll_state();
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Down,
                    3,
                ));
                self.y_offset = self.y_offset.saturating_add(3);
                EventResult::Handled
            }
            UiRawEvent::MouseDown { column, row } => {
                let pane = self
                    .scroll_state()
                    .with_window_size(area.height as usize, area.width as usize);
                if scroll_corner_hit(area, &pane, column, row) {
                    bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Down));
                    return EventResult::Handled;
                }
                if let Some(drag) = start_scroll_drag(area, &pane, column, row) {
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        ScrollActionKind::DragStart(crate::traits::ScrollAxis::Vertical),
                    ));
                    if let Some(offset) = drag_scroll_to_offset(area, &pane, drag, column, row) {
                        if matches!(drag.target, ScrollThumbHit::Vertical) {
                            let mut next = pane.clone();
                            next.offset = offset;
                            bus.publish(build_scroll_action(
                                &self.id,
                                &next,
                                ScrollActionKind::Dragged(crate::traits::ScrollAxis::Vertical),
                            ));
                            self.y_offset = offset;
                        }
                    }
                    self.scroll_drag = Some(drag);
                    return EventResult::Handled;
                }
                if let Some(hit) = scroll_arrow_hit(area, &pane, column, row) {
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
                        ScrollArrowHit::LineUp => self.y_offset = self.y_offset.saturating_sub(1),
                        ScrollArrowHit::LineDown => self.y_offset = self.y_offset.saturating_add(1),
                        ScrollArrowHit::ColLeft | ScrollArrowHit::ColRight => {}
                    }
                    return EventResult::Handled;
                }
                if let Some(hit) = scroll_track_hit(area, &pane, column, row) {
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
                            self.y_offset = self.y_offset.saturating_sub(area.height as usize)
                        }
                        ScrollTrackHit::PageDown => {
                            self.y_offset = self.y_offset.saturating_add(area.height as usize)
                        }
                        ScrollTrackHit::PageLeft | ScrollTrackHit::PageRight => {}
                    }
                    return EventResult::Handled;
                }
                if self.select_at(area, column, row, bus) {
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseDrag { column, row } => {
                let Some(drag) = self.scroll_drag else {
                    return EventResult::Bubble;
                };
                let pane = self
                    .scroll_state()
                    .with_window_size(area.height as usize, area.width as usize);
                if let Some(offset) = drag_scroll_to_offset(area, &pane, drag, column, row) {
                    if matches!(drag.target, ScrollThumbHit::Vertical) {
                        let mut next = pane.clone();
                        next.offset = offset;
                        bus.publish(build_scroll_action(
                            &self.id,
                            &next,
                            ScrollActionKind::Dragged(crate::traits::ScrollAxis::Vertical),
                        ));
                        self.y_offset = offset;
                    }
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseMove { column, row } => {
                self.hovered_index = self.cell_index_at(area, column, row);
                EventResult::Handled
            }
            UiRawEvent::MouseUp { .. } => {
                if self.scroll_drag.is_some() {
                    let pane = self
                        .scroll_state()
                        .with_window_size(area.height as usize, area.width as usize);
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        ScrollActionKind::DragEnd(crate::traits::ScrollAxis::Vertical),
                    ));
                }
                self.scroll_drag = None;
                EventResult::Bubble
            }
            _ => EventResult::Bubble,
        }
    }

    fn handle_action(&mut self, action: &UiAction) {
        let id = self.id.clone().into();
        if let Some((crate::traits::ScrollAxis::Vertical, value)) =
            scroll_action_offset(action, &id)
        {
            self.y_offset = value;
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for ColorGrid<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let Some(area) = self
            .chrome
            .border()
            .content_area(area, self.chrome.visual())
        else {
            return;
        };
        let pane = self.scroll_state().with_theme(&ctx.theme, self.focused);
        draw_scroll_pane(
            frame,
            area,
            &pane,
            |frame, content_area, y_range, _x_range| {
                let mut lines = Vec::new();
                for row in y_range.0..y_range.1 {
                    let mut spans = Vec::new();
                    for column in 0..self.columns {
                        let index = row * self.columns + column;
                        if index >= self.cells.len() {
                            break;
                        }
                        let cell = &self.cells[index];
                        let style = if self.selected_index == Some(index) {
                            Style::default()
                                .bg(cell.color)
                                .fg(contrast_color(cell.color))
                        } else if self.hovered_index == Some(index) {
                            Style::default()
                                .bg(cell.color)
                                .fg(contrast_color(cell.color))
                        } else {
                            Style::default().bg(cell.color).fg(cell.color)
                        };
                        let symbol = if self.selected_index == Some(index) {
                            "×"
                        } else if self.hovered_index == Some(index) {
                            "·"
                        } else {
                            " "
                        };
                        spans.push(Span::styled(symbol, style));
                    }
                    lines.push(Line::from(spans));
                }
                frame.render_widget(Paragraph::new(lines), content_area);
            },
        );
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for ColorGrid<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            self.size_constraint.apply_to(ComponentSize::new(
                (self.columns * self.cell_width()) as u16,
                self.rows().min(u16::MAX as usize) as u16,
            ))
        })
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for ColorGrid<Id> {
    fn value(&self) -> ComponentValue {
        self.selected_index
            .map(|index| ComponentValue::Numeric(index as i64))
            .unwrap_or(ComponentValue::Numeric(-1))
    }
}

impl<Id: Clone + Eq + Hash + 'static> SetValue for ColorGrid<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        let Some(index) = (match value {
            ComponentValue::Numeric(value) if value >= 0 => Some(value as usize),
            _ => None,
        }) else {
            return false;
        };
        if index >= self.cells.len() {
            return false;
        }
        self.selected_index = Some(index);
        true
    }
}

fn contrast_color(color: Color) -> Color {
    match color {
        Color::Indexed(index) if index < 16 || (232..=255).contains(&index) => Color::White,
        Color::Rgb(r, g, b) => {
            let luma = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000;
            if luma < 128 {
                Color::White
            } else {
                Color::Black
            }
        }
        Color::Reset
        | Color::Black
        | Color::DarkGray
        | Color::Blue
        | Color::Red
        | Color::Green
        | Color::Yellow
        | Color::Magenta
        | Color::Cyan => Color::White,
        _ => Color::Black,
    }
}

fn default_gradient_colors(columns: usize, rows: usize) -> Vec<ColorCell> {
    let columns = columns.max(2);
    let rows = rows.max(2);
    let mut cells = Vec::with_capacity(columns * rows);
    for y in 0..rows {
        let yn = y as f32 / (rows.saturating_sub(1)) as f32;
        for x in 0..columns {
            let xn = x as f32 / (columns.saturating_sub(1)) as f32;
            let hue = xn;
            let saturation = xn;
            let value = 1.0 - yn;
            let (r, g, b) = hsv_to_rgb(hue, saturation, value);
            cells.push(ColorCell::new(
                format!("{r:02X}{g:02X}{b:02X}"),
                Color::Rgb(r, g, b),
            ));
        }
    }
    if let Some(first) = cells.first_mut() {
        first.color = Color::Rgb(255, 255, 255);
    }
    if let Some(last) = cells.last_mut() {
        last.color = Color::Rgb(0, 0, 0);
    }
    cells
}

fn hsv_to_rgb(hue: f32, saturation: f32, value: f32) -> (u8, u8, u8) {
    let hue = (hue.fract() * 6.0).clamp(0.0, 5.999_999);
    let c = value * saturation;
    let x = c * (1.0 - ((hue % 2.0) - 1.0).abs());
    let m = value - c;

    let (r1, g1, b1) = match hue as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}
