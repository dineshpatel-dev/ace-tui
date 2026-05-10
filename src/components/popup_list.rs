use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::Line;
use ratatui::widgets::{Clear, Paragraph};

use crate::components::border::{BorderType, ComponentBorder};
use crate::components::scroll_pane::{ScrollPaneState, draw_scroll_pane};

#[derive(Clone, Debug, Default)]
pub struct PopupListStyle {
    pub border: ComponentBorder<()>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PopupListRenderInfo {
    pub outer: Option<Rect>,
    pub content: Option<Rect>,
    pub attached_below: bool,
}

pub fn measure_popup_list(
    anchor_outer: Rect,
    frame_area: Rect,
    parent_has_border: bool,
    popup_style: &PopupListStyle,
    desired_width: u16,
    item_count: usize,
    max_rows: usize,
) -> PopupListRenderInfo {
    if item_count == 0 || desired_width == 0 {
        return PopupListRenderInfo::default();
    }

    let desired_h = (max_rows.max(1).min(item_count) + 2) as u16;
    let below_y = if parent_has_border {
        anchor_outer
            .y
            .saturating_add(anchor_outer.height.saturating_sub(1))
    } else {
        anchor_outer.y.saturating_add(anchor_outer.height)
    };
    let below_space = frame_area
        .y
        .saturating_add(frame_area.height)
        .saturating_sub(below_y);
    let above_space = anchor_outer.y.saturating_sub(frame_area.y);

    let (drop_y, drop_h, attached_below) = if below_space >= desired_h || below_space >= above_space
    {
        (below_y, desired_h.min(below_space), true)
    } else if parent_has_border {
        let h = desired_h.min(above_space.saturating_add(1));
        (anchor_outer.y.saturating_add(1).saturating_sub(h), h, false)
    } else {
        let h = desired_h.min(above_space);
        (anchor_outer.y.saturating_sub(h), h, false)
    };

    if drop_h < 3 {
        return PopupListRenderInfo::default();
    }

    let outer_width = desired_width.max(4).min(frame_area.width.max(4));
    let max_x = frame_area
        .x
        .saturating_add(frame_area.width.saturating_sub(outer_width));
    let outer_x = anchor_outer.x.clamp(frame_area.x, max_x);
    let outer = Rect::new(outer_x, drop_y, outer_width, drop_h);
    let content = if popup_style.border.visual().has_border() {
        popup_style
            .border
            .content_area(outer, popup_style.border.visual())
    } else {
        Some(outer)
    };
    PopupListRenderInfo {
        outer: Some(outer),
        content,
        attached_below,
    }
}

pub fn draw_popup_list<F>(
    frame: &mut Frame<'_>,
    info: PopupListRenderInfo,
    parent_has_border: bool,
    popup_style: &PopupListStyle,
    total_cols: usize,
    total_items: usize,
    scroll: usize,
    mut line_at: F,
) where
    F: FnMut(usize, usize) -> Line<'static>,
{
    let Some(drop_outer) = info.outer else {
        return;
    };
    let Some(drop_content) = info.content else {
        return;
    };

    frame.render_widget(Clear, drop_outer);
    if popup_style.border.visual().has_border() {
        let border = popup_style.border.visual().clone();
        let _ = border.render(frame, drop_outer);
        if parent_has_border && info.attached_below {
            patch_attached_top_edge(frame, drop_outer, border.border_type(), border.style());
        }
    }

    let pane = popup_scroll_pane_state(drop_content, total_cols, total_items, scroll);

    draw_scroll_pane(frame, drop_content, &pane, |f, content, (start, end), _| {
        let row_w = content.width as usize;
        let mut lines = Vec::with_capacity(content.height as usize);
        for index in start..end {
            lines.push(line_at(index, row_w));
        }
        while lines.len() < content.height as usize {
            lines.push(Line::from(" ".repeat(row_w)));
        }
        f.render_widget(Paragraph::new(lines), content);
    });
}

pub fn popup_scroll_pane_state(
    content: Rect,
    total_cols: usize,
    total_items: usize,
    scroll: usize,
) -> ScrollPaneState {
    ScrollPaneState {
        offset: scroll,
        total_items,
        window_items: content.height as usize,
        x_offset: 0,
        total_cols,
        window_cols: content.width as usize,
        rail_style: Style::default().fg(Color::DarkGray),
        thumb_style: Style::default().fg(Color::LightCyan),
        show_scrollbar: true,
        show_horizontal_scrollbar: false,
        vertical_arrow_up: "\u{25B2}".to_string(),
        vertical_arrow_down: "\u{25BC}".to_string(),
        vertical_track: "\u{2591}".to_string(),
        vertical_thumb: "\u{2588}".to_string(),
        horizontal_arrow_left: "\u{25C4}".to_string(),
        horizontal_arrow_right: "\u{25BA}".to_string(),
        horizontal_track: "\u{2591}".to_string(),
        horizontal_thumb: "\u{2588}".to_string(),
        corner_glyph: "\u{2518}".to_string(),
    }
}

fn patch_attached_top_edge(
    frame: &mut Frame<'_>,
    outer: Rect,
    border_kind: BorderType,
    border_style: Style,
) {
    if outer.width < 2 || outer.height == 0 {
        return;
    }
    let set = border_kind.attached_dropdown_set();
    let buf = frame.buffer_mut();
    buf.set_string(outer.x, outer.y, set.top_left, border_style);
    if outer.width > 1 {
        buf.set_string(
            outer.x.saturating_add(outer.width.saturating_sub(1)),
            outer.y,
            set.top_right,
            border_style,
        );
    }
}

pub fn popup_index_from_point(
    info: PopupListRenderInfo,
    scroll: usize,
    item_count: usize,
    x: u16,
    y: u16,
) -> Option<usize> {
    let content = info.content?;
    if x < content.x
        || x >= content.x.saturating_add(content.width)
        || y < content.y
        || y >= content.y.saturating_add(content.height)
    {
        return None;
    }
    let row = (y - content.y) as usize;
    let index = scroll.saturating_add(row);
    (index < item_count).then_some(index)
}

pub fn point_inside_popup(info: PopupListRenderInfo, x: u16, y: u16) -> bool {
    info.outer.is_some_and(|rect| {
        x >= rect.x
            && x < rect.x.saturating_add(rect.width)
            && y >= rect.y
            && y < rect.y.saturating_add(rect.height)
    })
}
