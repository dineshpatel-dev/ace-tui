use std::cmp::{max, min};
use std::time::{Duration, Instant};

use crate::themes::{
    THEME_SCROLLBAR_COLORS, THEME_SCROLLBAR_COLORS_FOCUS, THEME_SCROLLBAR_CORNER,
    THEME_SCROLLBAR_HORIZONTAL_ARROW_LEFT, THEME_SCROLLBAR_HORIZONTAL_ARROW_RIGHT,
    THEME_SCROLLBAR_HORIZONTAL_THUMB, THEME_SCROLLBAR_HORIZONTAL_TRACKER,
    THEME_SCROLLBAR_VERTICAL_ARROW_DOWN, THEME_SCROLLBAR_VERTICAL_ARROW_UP,
    THEME_SCROLLBAR_VERTICAL_THUMB, THEME_SCROLLBAR_VERTICAL_TRACKER, Theme,
};
use crate::traits::{ScrollAxis, UiAction};
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

#[derive(Clone, Debug)]
pub struct ScrollPaneState {
    pub offset: usize,
    pub total_items: usize,
    pub window_items: usize,
    pub x_offset: usize,
    pub total_cols: usize,
    pub window_cols: usize,
    pub rail_style: Style,
    pub thumb_style: Style,
    pub show_scrollbar: bool,
    pub show_horizontal_scrollbar: bool,
    pub vertical_arrow_up: String,
    pub vertical_arrow_down: String,
    pub vertical_track: String,
    pub vertical_thumb: String,
    pub horizontal_arrow_left: String,
    pub horizontal_arrow_right: String,
    pub horizontal_track: String,
    pub horizontal_thumb: String,
    pub corner_glyph: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollArrowHit {
    LineUp,
    LineDown,
    ColLeft,
    ColRight,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollTrackHit {
    PageUp,
    PageDown,
    PageLeft,
    PageRight,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollActionKind {
    Up,
    PageUp,
    Down,
    PageDown,
    Left,
    PageLeft,
    Right,
    PageRight,
    DragStart(ScrollAxis),
    Dragged(ScrollAxis),
    DragEnd(ScrollAxis),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollbarRects {
    pub vertical: Option<Rect>,
    pub horizontal: Option<Rect>,
}

#[derive(Clone, Copy, Debug, Default)]
struct ScrollbarParts {
    arrow_start: Option<Rect>,
    arrow_end: Option<Rect>,
    thumb: Option<Rect>,
    track_before: Option<Rect>,
    track_after: Option<Rect>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollThumbHit {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScrollDragState {
    pub target: ScrollThumbHit,
    pub grip_offset: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScrollHitFlash {
    pub cell: Rect,
    pub until: Instant,
}

fn vertical_metrics(state: &ScrollPaneState) -> (usize, usize, usize) {
    (
        state.clamped_offset(),
        state.total_items,
        state.window_items,
    )
}

fn horizontal_metrics(state: &ScrollPaneState) -> (usize, usize, usize) {
    (
        state.clamped_x_offset(),
        state.total_cols,
        state.window_cols,
    )
}

pub fn build_scroll_action<Id>(id: &Id, state: &ScrollPaneState, kind: ScrollActionKind) -> UiAction
where
    Id: Clone + Into<crate::system::Id>,
{
    build_scroll_action_step(id, state, kind, 1)
}

pub fn build_scroll_action_step<Id>(
    id: &Id,
    state: &ScrollPaneState,
    kind: ScrollActionKind,
    step: usize,
) -> UiAction
where
    Id: Clone + Into<crate::system::Id>,
{
    match kind {
        ScrollActionKind::Up => {
            let (current, range, page_size) = vertical_metrics(state);
            UiAction::ScrollUp {
                id: id.clone().into(),
                value: current.saturating_sub(step),
                range,
                page_size,
            }
        }
        ScrollActionKind::PageUp => {
            let (current, range, page_size) = vertical_metrics(state);
            UiAction::ScrollPageUp {
                id: id.clone().into(),
                value: current.saturating_sub(page_size),
                range,
                page_size,
            }
        }
        ScrollActionKind::Down => {
            let (current, range, page_size) = vertical_metrics(state);
            UiAction::ScrollDown {
                id: id.clone().into(),
                value: min(current.saturating_add(step), state.max_offset()),
                range,
                page_size,
            }
        }
        ScrollActionKind::PageDown => {
            let (current, range, page_size) = vertical_metrics(state);
            UiAction::ScrollPageDown {
                id: id.clone().into(),
                value: min(current.saturating_add(page_size), state.max_offset()),
                range,
                page_size,
            }
        }
        ScrollActionKind::Left => {
            let (current, range, page_size) = horizontal_metrics(state);
            UiAction::ScrollLeft {
                id: id.clone().into(),
                value: current.saturating_sub(step),
                range,
                page_size,
            }
        }
        ScrollActionKind::PageLeft => {
            let (current, range, page_size) = horizontal_metrics(state);
            UiAction::ScrollPageLeft {
                id: id.clone().into(),
                value: current.saturating_sub(page_size),
                range,
                page_size,
            }
        }
        ScrollActionKind::Right => {
            let (current, range, page_size) = horizontal_metrics(state);
            UiAction::ScrollRight {
                id: id.clone().into(),
                value: min(current.saturating_add(step), state.max_x_offset()),
                range,
                page_size,
            }
        }
        ScrollActionKind::PageRight => {
            let (current, range, page_size) = horizontal_metrics(state);
            UiAction::ScrollPageRight {
                id: id.clone().into(),
                value: min(current.saturating_add(page_size), state.max_x_offset()),
                range,
                page_size,
            }
        }
        ScrollActionKind::DragStart(axis) => {
            let (value, range, page_size) = match axis {
                ScrollAxis::Vertical => vertical_metrics(state),
                ScrollAxis::Horizontal => horizontal_metrics(state),
            };
            UiAction::ScrollDragStart {
                id: id.clone().into(),
                axis,
                value,
                range,
                page_size,
            }
        }
        ScrollActionKind::Dragged(axis) => {
            let (value, range, page_size) = match axis {
                ScrollAxis::Vertical => vertical_metrics(state),
                ScrollAxis::Horizontal => horizontal_metrics(state),
            };
            UiAction::ScrollDragged {
                id: id.clone().into(),
                axis,
                value,
                range,
                page_size,
            }
        }
        ScrollActionKind::DragEnd(axis) => {
            let (value, range, page_size) = match axis {
                ScrollAxis::Vertical => vertical_metrics(state),
                ScrollAxis::Horizontal => horizontal_metrics(state),
            };
            UiAction::ScrollDragEnd {
                id: id.clone().into(),
                axis,
                value,
                range,
                page_size,
            }
        }
    }
}

pub fn scroll_action_offset(
    action: &UiAction,
    id: &crate::system::Id,
) -> Option<(ScrollAxis, usize)> {
    match action {
        UiAction::ScrollUp {
            id: action_id,
            value,
            ..
        }
        | UiAction::ScrollPageUp {
            id: action_id,
            value,
            ..
        }
        | UiAction::ScrollDown {
            id: action_id,
            value,
            ..
        }
        | UiAction::ScrollPageDown {
            id: action_id,
            value,
            ..
        } if action_id == id => Some((ScrollAxis::Vertical, *value)),
        UiAction::ScrollLeft {
            id: action_id,
            value,
            ..
        }
        | UiAction::ScrollPageLeft {
            id: action_id,
            value,
            ..
        }
        | UiAction::ScrollRight {
            id: action_id,
            value,
            ..
        }
        | UiAction::ScrollPageRight {
            id: action_id,
            value,
            ..
        } if action_id == id => Some((ScrollAxis::Horizontal, *value)),
        UiAction::ScrollDragStart {
            id: action_id,
            axis,
            value,
            ..
        }
        | UiAction::ScrollDragged {
            id: action_id,
            axis,
            value,
            ..
        }
        | UiAction::ScrollDragEnd {
            id: action_id,
            axis,
            value,
            ..
        } if action_id == id => Some((*axis, *value)),
        _ => None,
    }
}

impl ScrollPaneState {
    pub fn with_theme(&self, theme: &Theme, focused: bool) -> Self {
        let mut next = self.clone();
        let colors = if focused {
            theme.fgbg_or_default(THEME_SCROLLBAR_COLORS_FOCUS)
        } else {
            theme.fgbg_or_default(THEME_SCROLLBAR_COLORS)
        };
        next.rail_style = Style::default().fg(colors.fg).bg(colors.bg);
        next.thumb_style = Style::default().fg(colors.fg).bg(colors.bg);
        next.vertical_arrow_up =
            theme.text_or_default(THEME_SCROLLBAR_VERTICAL_ARROW_UP, "\u{25B2}");
        next.vertical_arrow_down =
            theme.text_or_default(THEME_SCROLLBAR_VERTICAL_ARROW_DOWN, "\u{25BC}");
        next.vertical_track = theme.text_or_default(THEME_SCROLLBAR_VERTICAL_TRACKER, "\u{2591}");
        next.vertical_thumb = theme.text_or_default(THEME_SCROLLBAR_VERTICAL_THUMB, "\u{2588}");
        next.horizontal_arrow_left =
            theme.text_or_default(THEME_SCROLLBAR_HORIZONTAL_ARROW_LEFT, "\u{25C4}");
        next.horizontal_arrow_right =
            theme.text_or_default(THEME_SCROLLBAR_HORIZONTAL_ARROW_RIGHT, "\u{25BA}");
        next.horizontal_track =
            theme.text_or_default(THEME_SCROLLBAR_HORIZONTAL_TRACKER, "\u{2591}");
        next.horizontal_thumb = theme.text_or_default(THEME_SCROLLBAR_HORIZONTAL_THUMB, "\u{2588}");
        next.corner_glyph = theme.text_or_default(THEME_SCROLLBAR_CORNER, "\u{2518}");
        next
    }

    pub fn max_offset(&self) -> usize {
        self.total_items.saturating_sub(self.window_items)
    }

    pub fn clamped_offset(&self) -> usize {
        min(self.offset, self.max_offset())
    }

    pub fn visible_range(&self) -> (usize, usize) {
        let start = min(self.clamped_offset(), self.total_items);
        let end = min(start + self.window_items, self.total_items);
        (start, end)
    }

    pub fn max_x_offset(&self) -> usize {
        self.total_cols.saturating_sub(self.window_cols)
    }

    pub fn clamped_x_offset(&self) -> usize {
        min(self.x_offset, self.max_x_offset())
    }

    pub fn visible_x_range(&self) -> (usize, usize) {
        let start = min(self.clamped_x_offset(), self.total_cols);
        let end = min(start + self.window_cols, self.total_cols);
        (start, end)
    }

    pub fn with_window_size(&self, window_items: usize, window_cols: usize) -> Self {
        let mut next = self.clone();
        next.window_items = window_items;
        next.window_cols = window_cols;
        next
    }
}

pub fn draw_scroll_pane<F>(frame: &mut Frame, area: Rect, state: &ScrollPaneState, draw_content: F)
where
    F: FnOnce(&mut Frame, Rect, (usize, usize), (usize, usize)),
{
    if area.width == 0 || area.height == 0 {
        return;
    }

    let mut needs_v = false;
    let mut needs_h = false;

    // Two-pass settle: each scrollbar can force the other by shrinking viewport.
    for _ in 0..3 {
        let content_w = area.width.saturating_sub(if needs_v { 1 } else { 0 }) as usize;
        let content_h = area.height.saturating_sub(if needs_h { 1 } else { 0 }) as usize;
        let new_v = state.show_scrollbar && state.total_items > content_h;
        let new_h = state.show_horizontal_scrollbar && state.total_cols > content_w;
        if new_v == needs_v && new_h == needs_h {
            break;
        }
        needs_v = new_v;
        needs_h = new_h;
    }

    let content_w = area.width.saturating_sub(if needs_v { 1 } else { 0 });
    let content_h = area.height.saturating_sub(if needs_h { 1 } else { 0 });
    let content_area = Rect::new(area.x, area.y, content_w, content_h);

    let effective = state.with_window_size(content_h as usize, content_w as usize);
    let y_range = effective.visible_range();
    let x_range = effective.visible_x_range();
    draw_content(frame, content_area, y_range, x_range);

    if needs_v && content_h > 0 {
        let vbar = Rect::new(area.x + content_w, area.y, 1, content_h);
        draw_vertical_scrollbar(frame, vbar, &effective);
    }
    if needs_h && content_w > 0 {
        let hbar = Rect::new(area.x, area.y + content_h, content_w, 1);
        draw_horizontal_scrollbar(frame, hbar, &effective);
    }
    if needs_v && needs_h {
        let buf = frame.buffer_mut();
        let cell = &mut buf[(area.x + content_w, area.y + content_h)];
        cell.set_symbol(&state.corner_glyph);
        cell.set_style(state.rail_style);
    }
}

fn draw_vertical_scrollbar(frame: &mut Frame, area: Rect, state: &ScrollPaneState) {
    let h = area.height as usize;
    if h == 0 {
        return;
    }

    let buf = frame.buffer_mut();
    for i in 0..h {
        let y = area.y + i as u16;
        let symbol = if i == 0 {
            state.vertical_arrow_up.as_str()
        } else if i == h - 1 {
            state.vertical_arrow_down.as_str()
        } else {
            state.vertical_track.as_str()
        };
        let cell = &mut buf[(area.x, y)];
        cell.set_symbol(symbol);
        cell.set_style(state.rail_style);
    }

    let track_h = h.saturating_sub(2);
    if track_h == 0
        || state.total_items == 0
        || state.window_items == 0
        || state.total_items <= state.window_items
    {
        return;
    }

    let max_offset = state.max_offset();
    let offset = state.clamped_offset();
    let thumb_size = max(1, (track_h * state.window_items) / state.total_items);
    let thumb_top = if max_offset == 0 || track_h <= thumb_size {
        0
    } else {
        (offset * (track_h - thumb_size)) / max_offset
    };
    let thumb_bottom = min(track_h, thumb_top + thumb_size);

    for track_row in (thumb_top + 1)..=thumb_bottom {
        let y = area.y + track_row as u16;
        let cell = &mut buf[(area.x, y)];
        cell.set_symbol(&state.vertical_thumb);
        cell.set_style(state.thumb_style);
    }
}

pub fn compute_scrollbar_rects(area: Rect, state: &ScrollPaneState) -> ScrollbarRects {
    if area.width == 0 || area.height == 0 {
        return ScrollbarRects::default();
    }

    let mut needs_v = false;
    let mut needs_h = false;

    for _ in 0..3 {
        let content_w = area.width.saturating_sub(if needs_v { 1 } else { 0 }) as usize;
        let content_h = area.height.saturating_sub(if needs_h { 1 } else { 0 }) as usize;
        let new_v = state.show_scrollbar && state.total_items > content_h;
        let new_h = state.show_horizontal_scrollbar && state.total_cols > content_w;
        if new_v == needs_v && new_h == needs_h {
            break;
        }
        needs_v = new_v;
        needs_h = new_h;
    }

    let content_w = area.width.saturating_sub(if needs_v { 1 } else { 0 });
    let content_h = area.height.saturating_sub(if needs_h { 1 } else { 0 });

    let vertical = if needs_v && content_h > 0 {
        Some(Rect::new(area.x + content_w, area.y, 1, content_h))
    } else {
        None
    };
    let horizontal = if needs_h && content_w > 0 {
        Some(Rect::new(area.x, area.y + content_h, content_w, 1))
    } else {
        None
    };

    ScrollbarRects {
        vertical,
        horizontal,
    }
}

pub fn effective_scroll_pane_state(area: Rect, state: &ScrollPaneState) -> ScrollPaneState {
    let (_, _, _, _, effective) = settled_layout(area, state);
    effective
}

pub fn scroll_corner_hit(area: Rect, state: &ScrollPaneState, x: u16, y: u16) -> bool {
    let rects = compute_scrollbar_rects(area, state);
    let (Some(vertical), Some(horizontal)) = (rects.vertical, rects.horizontal) else {
        return false;
    };
    let corner = Rect::new(vertical.x, horizontal.y, 1, 1);
    point_in_rect(x, y, corner)
}

pub fn scroll_hit_cell(area: Rect, state: &ScrollPaneState, x: u16, y: u16) -> Option<Rect> {
    let rects = compute_scrollbar_rects(area, state);
    if let Some(vertical) = rects.vertical
        && x == vertical.x
        && y >= vertical.y
        && y < vertical.y.saturating_add(vertical.height)
    {
        return Some(Rect::new(vertical.x, y, 1, 1));
    }
    if let Some(horizontal) = rects.horizontal
        && y == horizontal.y
        && x >= horizontal.x
        && x < horizontal.x.saturating_add(horizontal.width)
    {
        return Some(Rect::new(x, horizontal.y, 1, 1));
    }
    None
}

pub fn new_scroll_hit_flash(
    area: Rect,
    state: &ScrollPaneState,
    x: u16,
    y: u16,
) -> Option<ScrollHitFlash> {
    let cell = if let Some(hit) = scroll_arrow_hit(area, state, x, y) {
        match hit {
            ScrollArrowHit::LineUp => vertical_scrollbar_parts(area, state).arrow_start,
            ScrollArrowHit::LineDown => vertical_scrollbar_parts(area, state).arrow_end,
            ScrollArrowHit::ColLeft => horizontal_scrollbar_parts(area, state).arrow_start,
            ScrollArrowHit::ColRight => horizontal_scrollbar_parts(area, state).arrow_end,
        }
    } else if scroll_corner_hit(area, state, x, y) {
        let rects = compute_scrollbar_rects(area, state);
        match (rects.vertical, rects.horizontal) {
            (Some(vertical), Some(horizontal)) => Some(Rect::new(vertical.x, horizontal.y, 1, 1)),
            _ => None,
        }
    } else if scroll_thumb_hit(area, state, x, y).is_some() {
        scroll_hit_cell(area, state, x, y)
    } else if scroll_track_hit(area, state, x, y).is_some() {
        scroll_hit_cell(area, state, x, y)
    } else {
        None
    };

    cell.map(|cell| ScrollHitFlash {
        cell,
        until: Instant::now() + Duration::from_millis(250),
    })
}

pub fn render_scroll_hit_flash(buf: &mut Buffer, flash: Option<ScrollHitFlash>) {
    let Some(flash) = flash else {
        return;
    };
    if Instant::now() >= flash.until {
        return;
    }
    if let Some(cell) = buf.cell_mut((flash.cell.x, flash.cell.y)) {
        cell.set_style(cell.style().add_modifier(Modifier::REVERSED));
    }
}

fn settled_layout(area: Rect, state: &ScrollPaneState) -> (bool, bool, u16, u16, ScrollPaneState) {
    let mut needs_v = false;
    let mut needs_h = false;

    for _ in 0..3 {
        let content_w = area.width.saturating_sub(if needs_v { 1 } else { 0 }) as usize;
        let content_h = area.height.saturating_sub(if needs_h { 1 } else { 0 }) as usize;
        let new_v = state.show_scrollbar && state.total_items > content_h;
        let new_h = state.show_horizontal_scrollbar && state.total_cols > content_w;
        if new_v == needs_v && new_h == needs_h {
            break;
        }
        needs_v = new_v;
        needs_h = new_h;
    }

    let content_w = area.width.saturating_sub(if needs_v { 1 } else { 0 });
    let content_h = area.height.saturating_sub(if needs_h { 1 } else { 0 });
    let effective = state.with_window_size(content_h as usize, content_w as usize);
    (needs_v, needs_h, content_w, content_h, effective)
}

pub fn compute_thumb_rects(area: Rect, state: &ScrollPaneState) -> ScrollbarRects {
    if area.width == 0 || area.height == 0 {
        return ScrollbarRects::default();
    }

    let (needs_v, needs_h, content_w, content_h, effective) = settled_layout(area, state);
    let mut vertical = None;
    let mut horizontal = None;

    if needs_v && content_h > 0 {
        let vbar = Rect::new(area.x + content_w, area.y, 1, content_h);
        let h = vbar.height as usize;
        let track_h = h.saturating_sub(2);
        if track_h > 0
            && effective.total_items > effective.window_items
            && effective.window_items > 0
        {
            let max_offset = effective.max_offset();
            let offset = effective.clamped_offset();
            let thumb_size = max(
                1,
                (track_h * effective.window_items) / effective.total_items,
            );
            let thumb_top = if max_offset == 0 || track_h <= thumb_size {
                0
            } else {
                (offset * (track_h - thumb_size)) / max_offset
            };
            vertical = Some(Rect::new(
                vbar.x,
                vbar.y + (thumb_top + 1) as u16,
                1,
                thumb_size as u16,
            ));
        }
    }

    if needs_h && content_w > 0 {
        let hbar = Rect::new(area.x, area.y + content_h, content_w, 1);
        let w = hbar.width as usize;
        let track_w = w.saturating_sub(2);
        if track_w > 0 && effective.total_cols > effective.window_cols && effective.window_cols > 0
        {
            let max_offset = effective.max_x_offset();
            let offset = effective.clamped_x_offset();
            let thumb_size = max(1, (track_w * effective.window_cols) / effective.total_cols);
            let thumb_left = if max_offset == 0 || track_w <= thumb_size {
                0
            } else {
                (offset * (track_w - thumb_size)) / max_offset
            };
            horizontal = Some(Rect::new(
                hbar.x + (thumb_left + 1) as u16,
                hbar.y,
                thumb_size as u16,
                1,
            ));
        }
    }

    ScrollbarRects {
        vertical,
        horizontal,
    }
}

fn vertical_scrollbar_parts(area: Rect, state: &ScrollPaneState) -> ScrollbarParts {
    let (_, _, _, _, effective) = settled_layout(area, state);
    let Some(vbar) = compute_scrollbar_rects(area, state).vertical else {
        return ScrollbarParts::default();
    };
    let arrow_start = Some(Rect::new(vbar.x, vbar.y, 1, 1));
    let arrow_end = Some(Rect::new(
        vbar.x,
        vbar.y.saturating_add(vbar.height.saturating_sub(1)),
        1,
        1,
    ));

    let track_h = (vbar.height as usize).saturating_sub(2);
    if track_h == 0
        || effective.total_items <= effective.window_items
        || effective.window_items == 0
    {
        return ScrollbarParts {
            arrow_start,
            arrow_end,
            thumb: None,
            track_before: Some(Rect::new(
                vbar.x,
                vbar.y.saturating_add(1),
                1,
                track_h as u16,
            )),
            track_after: None,
        };
    }

    let thumb_size = max(
        1,
        (track_h * effective.window_items) / effective.total_items,
    );
    let max_offset = effective.max_offset();
    let offset = effective.clamped_offset();
    let thumb_top = if max_offset == 0 || track_h <= thumb_size {
        0
    } else {
        (offset * (track_h - thumb_size)) / max_offset
    };
    let thumb = Rect::new(
        vbar.x,
        vbar.y + (thumb_top + 1) as u16,
        1,
        thumb_size as u16,
    );
    let before_h = thumb_top as u16;
    let after_h = track_h.saturating_sub(thumb_top + thumb_size) as u16;
    ScrollbarParts {
        arrow_start,
        arrow_end,
        thumb: Some(thumb),
        track_before: (before_h > 0).then_some(Rect::new(vbar.x, vbar.y + 1, 1, before_h)),
        track_after: (after_h > 0).then_some(Rect::new(
            vbar.x,
            thumb.y.saturating_add(thumb.height),
            1,
            after_h,
        )),
    }
}

fn horizontal_scrollbar_parts(area: Rect, state: &ScrollPaneState) -> ScrollbarParts {
    let (_, _, _, _, effective) = settled_layout(area, state);
    let Some(hbar) = compute_scrollbar_rects(area, state).horizontal else {
        return ScrollbarParts::default();
    };
    let arrow_start = Some(Rect::new(hbar.x, hbar.y, 1, 1));
    let arrow_end = Some(Rect::new(
        hbar.x.saturating_add(hbar.width.saturating_sub(1)),
        hbar.y,
        1,
        1,
    ));

    let track_w = (hbar.width as usize).saturating_sub(2);
    if track_w == 0 || effective.total_cols <= effective.window_cols || effective.window_cols == 0 {
        return ScrollbarParts {
            arrow_start,
            arrow_end,
            thumb: None,
            track_before: Some(Rect::new(
                hbar.x.saturating_add(1),
                hbar.y,
                track_w as u16,
                1,
            )),
            track_after: None,
        };
    }

    let thumb_size = max(1, (track_w * effective.window_cols) / effective.total_cols);
    let max_offset = effective.max_x_offset();
    let offset = effective.clamped_x_offset();
    let thumb_left = if max_offset == 0 || track_w <= thumb_size {
        0
    } else {
        (offset * (track_w - thumb_size)) / max_offset
    };
    let thumb = Rect::new(
        hbar.x + (thumb_left + 1) as u16,
        hbar.y,
        thumb_size as u16,
        1,
    );
    let before_w = thumb_left as u16;
    let after_w = track_w.saturating_sub(thumb_left + thumb_size) as u16;
    ScrollbarParts {
        arrow_start,
        arrow_end,
        thumb: Some(thumb),
        track_before: (before_w > 0).then_some(Rect::new(hbar.x + 1, hbar.y, before_w, 1)),
        track_after: (after_w > 0).then_some(Rect::new(
            thumb.x.saturating_add(thumb.width),
            hbar.y,
            after_w,
            1,
        )),
    }
}

fn point_in_rect(x: u16, y: u16, rect: Rect) -> bool {
    x >= rect.x
        && x < rect.x.saturating_add(rect.width)
        && y >= rect.y
        && y < rect.y.saturating_add(rect.height)
}

pub fn scroll_thumb_hit(
    area: Rect,
    state: &ScrollPaneState,
    x: u16,
    y: u16,
) -> Option<ScrollThumbHit> {
    let vparts = vertical_scrollbar_parts(area, state);
    if let Some(v) = vparts.thumb
        && point_in_rect(x, y, v)
    {
        return Some(ScrollThumbHit::Vertical);
    }
    let hparts = horizontal_scrollbar_parts(area, state);
    if let Some(h) = hparts.thumb
        && point_in_rect(x, y, h)
    {
        return Some(ScrollThumbHit::Horizontal);
    }
    None
}

pub fn start_scroll_drag(
    area: Rect,
    state: &ScrollPaneState,
    x: u16,
    y: u16,
) -> Option<ScrollDragState> {
    let vparts = vertical_scrollbar_parts(area, state);
    if let Some(v) = vparts.thumb {
        if point_in_rect(x, y, v) {
            return Some(ScrollDragState {
                target: ScrollThumbHit::Vertical,
                grip_offset: y.saturating_sub(v.y) as usize,
            });
        }
        if let Some(track_before) = vparts.track_before
            && point_in_rect(x, y, track_before)
        {
            return Some(ScrollDragState {
                target: ScrollThumbHit::Vertical,
                grip_offset: (v.height as usize) / 2,
            });
        }
        if let Some(track_after) = vparts.track_after
            && point_in_rect(x, y, track_after)
        {
            return Some(ScrollDragState {
                target: ScrollThumbHit::Vertical,
                grip_offset: (v.height as usize) / 2,
            });
        }
    }
    let hparts = horizontal_scrollbar_parts(area, state);
    if let Some(h) = hparts.thumb {
        if point_in_rect(x, y, h) {
            return Some(ScrollDragState {
                target: ScrollThumbHit::Horizontal,
                grip_offset: x.saturating_sub(h.x) as usize,
            });
        }
        if let Some(track_before) = hparts.track_before
            && point_in_rect(x, y, track_before)
        {
            return Some(ScrollDragState {
                target: ScrollThumbHit::Horizontal,
                grip_offset: (h.width as usize) / 2,
            });
        }
        if let Some(track_after) = hparts.track_after
            && point_in_rect(x, y, track_after)
        {
            return Some(ScrollDragState {
                target: ScrollThumbHit::Horizontal,
                grip_offset: (h.width as usize) / 2,
            });
        }
    }
    None
}

pub fn drag_scroll_to_offset(
    area: Rect,
    state: &ScrollPaneState,
    drag: ScrollDragState,
    x: u16,
    y: u16,
) -> Option<usize> {
    match drag.target {
        ScrollThumbHit::Vertical => drag_vertical_to_offset(area, state, y, drag.grip_offset),
        ScrollThumbHit::Horizontal => drag_horizontal_to_offset(area, state, x, drag.grip_offset),
    }
}

pub fn drag_vertical_to_offset(
    area: Rect,
    state: &ScrollPaneState,
    y: u16,
    grip_offset: usize,
) -> Option<usize> {
    let (_, _, _, _, effective) = settled_layout(area, state);
    let vbar = compute_scrollbar_rects(area, state).vertical?;
    if effective.total_items <= effective.window_items || effective.window_items == 0 {
        return None;
    }

    let track_h = (vbar.height as usize).saturating_sub(2);
    if track_h == 0 {
        return None;
    }
    let thumb_size = max(
        1,
        (track_h * effective.window_items) / effective.total_items,
    );
    let max_offset = effective.max_offset();
    let max_thumb_top = track_h.saturating_sub(thumb_size);
    if max_thumb_top == 0 {
        return Some(0);
    }
    let rel = (y.saturating_sub(vbar.y) as usize)
        .saturating_sub(1)
        .saturating_sub(grip_offset)
        .min(max_thumb_top);
    Some(((rel * max_offset) / max_thumb_top).min(max_offset))
}

pub fn drag_horizontal_to_offset(
    area: Rect,
    state: &ScrollPaneState,
    x: u16,
    grip_offset: usize,
) -> Option<usize> {
    let (_, _, _, _, effective) = settled_layout(area, state);
    let hbar = compute_scrollbar_rects(area, state).horizontal?;
    if effective.total_cols <= effective.window_cols || effective.window_cols == 0 {
        return None;
    }

    let track_w = (hbar.width as usize).saturating_sub(2);
    if track_w == 0 {
        return None;
    }
    let thumb_size = max(1, (track_w * effective.window_cols) / effective.total_cols);
    let max_offset = effective.max_x_offset();
    let max_thumb_left = track_w.saturating_sub(thumb_size);
    if max_thumb_left == 0 {
        return Some(0);
    }
    let rel = (x.saturating_sub(hbar.x) as usize)
        .saturating_sub(1)
        .saturating_sub(grip_offset)
        .min(max_thumb_left);
    Some(((rel * max_offset) / max_thumb_left).min(max_offset))
}

pub fn scroll_arrow_hit(
    area: Rect,
    state: &ScrollPaneState,
    x: u16,
    y: u16,
) -> Option<ScrollArrowHit> {
    let vparts = vertical_scrollbar_parts(area, state);
    if let Some(rect) = vparts.arrow_start
        && point_in_rect(x, y, rect)
    {
        return Some(ScrollArrowHit::LineUp);
    }
    if let Some(rect) = vparts.arrow_end
        && point_in_rect(x, y, rect)
    {
        return Some(ScrollArrowHit::LineDown);
    }

    let hparts = horizontal_scrollbar_parts(area, state);
    if let Some(rect) = hparts.arrow_start
        && point_in_rect(x, y, rect)
    {
        return Some(ScrollArrowHit::ColLeft);
    }
    if let Some(rect) = hparts.arrow_end
        && point_in_rect(x, y, rect)
    {
        return Some(ScrollArrowHit::ColRight);
    }

    None
}

pub fn scroll_track_hit(
    area: Rect,
    state: &ScrollPaneState,
    x: u16,
    y: u16,
) -> Option<ScrollTrackHit> {
    let vparts = vertical_scrollbar_parts(area, state);
    if let Some(rect) = vparts.track_before
        && point_in_rect(x, y, rect)
    {
        return Some(ScrollTrackHit::PageUp);
    }
    if let Some(rect) = vparts.track_after
        && point_in_rect(x, y, rect)
    {
        return Some(ScrollTrackHit::PageDown);
    }

    let hparts = horizontal_scrollbar_parts(area, state);
    if let Some(rect) = hparts.track_before
        && point_in_rect(x, y, rect)
    {
        return Some(ScrollTrackHit::PageLeft);
    }
    if let Some(rect) = hparts.track_after
        && point_in_rect(x, y, rect)
    {
        return Some(ScrollTrackHit::PageRight);
    }

    None
}

fn draw_horizontal_scrollbar(frame: &mut Frame, area: Rect, state: &ScrollPaneState) {
    let w = area.width as usize;
    if w == 0 {
        return;
    }

    let buf = frame.buffer_mut();
    for i in 0..w {
        let x = area.x + i as u16;
        let symbol = if i == 0 {
            state.horizontal_arrow_left.as_str()
        } else if i == w - 1 {
            state.horizontal_arrow_right.as_str()
        } else {
            state.horizontal_track.as_str()
        };
        let cell = &mut buf[(x, area.y)];
        cell.set_symbol(symbol);
        cell.set_style(state.rail_style);
    }

    let track_w = w.saturating_sub(2);
    if track_w == 0
        || state.total_cols == 0
        || state.window_cols == 0
        || state.total_cols <= state.window_cols
    {
        return;
    }

    let max_offset = state.max_x_offset();
    let offset = state.clamped_x_offset();
    let thumb_size = max(1, (track_w * state.window_cols) / state.total_cols);
    let thumb_left = if max_offset == 0 || track_w <= thumb_size {
        0
    } else {
        (offset * (track_w - thumb_size)) / max_offset
    };
    let thumb_right = min(track_w, thumb_left + thumb_size);

    for track_col in (thumb_left + 1)..=thumb_right {
        let x = area.x + track_col as u16;
        let cell = &mut buf[(x, area.y)];
        cell.set_symbol(&state.horizontal_thumb);
        cell.set_style(state.thumb_style);
    }
}
