use std::cell::RefCell;
use std::hash::Hash;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::components::border::BorderType;
use crate::components::pane::Pane;
use crate::system::EventBus;
use crate::themes::{
    THEME_BORDER, THEME_BORDER_FOCUS, THEME_BORDER_RESIZE, THEME_BORDER_TYPE, THEME_SPLIT_BAR,
    THEME_SPLIT_BAR_HOVER, THEME_SPLIT_MANAGED, Theme, ThemeValue,
};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, ThemeBinding, Themed, UiAction, UiRawEvent, Widget, WidgetNode,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplitDirection {
    Horizontal,
    Vertical,
}

struct SplitChild<Id: Clone + Eq + Hash> {
    widget: Box<dyn WidgetNode<Id>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SplitDrag {
    divider_index: usize,
    origin_column: u16,
    origin_row: u16,
    before_size: u16,
    after_size: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RenderedSplitCell {
    x: u16,
    y: u16,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
}

impl RenderedSplitCell {
    fn has_horizontal(self) -> bool {
        self.left || self.right
    }

    fn has_vertical(self) -> bool {
        self.up || self.down
    }
}

pub struct SplitPane<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    direction: SplitDirection,
    children: Vec<SplitChild<Id>>,
    split_sizes: Vec<u16>,
    active_child: Option<usize>,
    focused: bool,
    theme_binding: ThemeBinding,
    hovered_divider: Option<usize>,
    drag: Option<SplitDrag>,
    /// When `true` the divider between children is drawn as a plain `│`/`─` bar
    /// using `THEME_SPLIT_BAR` / `THEME_SPLIT_BAR_HOVER` instead of border-join
    /// symbols, and children receive `THEME_SPLIT_MANAGED = true` so they can
    /// suppress their own resize-corner indicator.
    show_split_bar: bool,
    allow_divider_resize: bool,
    rendered_split_cells: RefCell<Vec<RenderedSplitCell>>,
}

impl<Id: Clone + Eq + Hash + 'static> SplitPane<Id> {
    pub fn new(id: Id, direction: SplitDirection) -> Self {
        Self {
            id,
            direction,
            children: Vec::new(),
            split_sizes: Vec::new(),
            active_child: None,
            focused: false,
            theme_binding: ThemeBinding::default(),
            hovered_divider: None,
            drag: None,
            show_split_bar: false,
            allow_divider_resize: false,
            rendered_split_cells: RefCell::new(Vec::new()),
        }
    }

    pub fn horizontal(id: Id) -> Self {
        Self::new(id, SplitDirection::Horizontal)
    }

    pub fn vertical(id: Id) -> Self {
        Self::new(id, SplitDirection::Vertical)
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme);
        self
    }

    /// Show a visual split bar (`│` / `─`) between children.
    ///
    /// When enabled the bar uses `THEME_SPLIT_BAR` (dim) normally and
    /// `THEME_SPLIT_BAR_HOVER` when the cursor is over it or it is being
    /// dragged.  Also sets `allow_divider_resize = true` and propagates
    /// `THEME_SPLIT_MANAGED` to children so they suppress their own resize
    /// corner indicator.
    pub fn with_split_bar(mut self, show: bool) -> Self {
        self.show_split_bar = show;
        if show {
            self.allow_divider_resize = true;
        }
        self
    }

    pub fn with_divider_resize(mut self, allow: bool) -> Self {
        self.allow_divider_resize = allow;
        self
    }

    pub fn with_split_sizes(mut self, split_sizes: Vec<u16>) -> Self {
        self.split_sizes = split_sizes;
        self
    }

    pub fn add<W: WidgetNode<Id> + 'static>(mut self, child: W) -> Self {
        let index = self.children.len();
        if self.split_sizes.len() <= index {
            self.split_sizes
                .push(self.primary_size(child.size_hint().preferred).max(1));
        }
        self.children.push(SplitChild {
            widget: Box::new(child),
        });
        self
    }

    pub fn add_boxed(mut self, child: Box<dyn WidgetNode<Id>>) -> Self {
        let index = self.children.len();
        if self.split_sizes.len() <= index {
            self.split_sizes
                .push(self.primary_size(child.size_hint().preferred).max(1));
        }
        self.children.push(SplitChild { widget: child });
        self
    }

    pub fn child_count(&self) -> usize {
        self.children.len()
    }

    pub fn child(&self, index: usize) -> Option<&dyn Widget> {
        self.children
            .get(index)
            .map(|child| child.widget.as_ref() as &dyn Widget)
    }

    pub fn child_mut(&mut self, index: usize) -> Option<&mut dyn Widget> {
        self.children
            .get_mut(index)
            .map(|child| child.widget.as_mut() as &mut dyn Widget)
    }

    pub fn child_as<T: 'static>(&self, index: usize) -> Option<&T> {
        self.child(index)?.as_any().downcast_ref::<T>()
    }

    pub fn child_as_mut<T: 'static>(&mut self, index: usize) -> Option<&mut T> {
        self.child_mut(index)?.as_any_mut().downcast_mut::<T>()
    }

    pub fn child_by_id(&self, id: &Id) -> Option<&dyn Widget> {
        self.children
            .iter()
            .find(|child| child.widget.widget_id() == id)
            .map(|child| child.widget.as_ref() as &dyn Widget)
    }

    pub fn child_by_id_mut(&mut self, id: &Id) -> Option<&mut dyn Widget> {
        self.children
            .iter_mut()
            .find(|child| child.widget.widget_id() == id)
            .map(|child| child.widget.as_mut() as &mut dyn Widget)
    }

    pub fn child_as_by_id<T: 'static>(&self, id: &Id) -> Option<&T> {
        self.child_by_id(id)?.as_any().downcast_ref::<T>()
    }

    pub fn child_as_by_id_mut<T: 'static>(&mut self, id: &Id) -> Option<&mut T> {
        self.child_by_id_mut(id)?.as_any_mut().downcast_mut::<T>()
    }

    pub fn set_active_child(&mut self, index: Option<usize>) {
        self.active_child = index.filter(|&idx| {
            self.children
                .get(idx)
                .is_some_and(|child| child.widget.can_focus())
        });
        self.sync_child_focus();
    }

    pub fn is_resizable(&self) -> bool {
        self.children.len() > 1
    }

    pub fn tooltip_at(
        &self,
        area: Rect,
        column: u16,
        row: u16,
    ) -> Option<crate::system::TooltipTarget<Id>> {
        if self.divider_hit(area, column, row).is_some() {
            return None;
        }
        let child_areas = self.child_areas(area);
        for (index, child_area) in child_areas.iter().copied().enumerate().rev() {
            if !point_in_rect(column, row, child_area) {
                continue;
            }
            let child = &self.children[index].widget;
            if let Some(split) = child.as_any().downcast_ref::<SplitPane<Id>>() {
                if let Some(target) = split.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(pane) = child.as_any().downcast_ref::<Pane<Id>>() {
                if let Some(target) = pane.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            }
        }
        None
    }

    fn primary_size(&self, size: ComponentSize) -> u16 {
        match self.direction {
            SplitDirection::Horizontal => size.width,
            SplitDirection::Vertical => size.height,
        }
    }

    fn child_areas(&self, area: Rect) -> Vec<Rect> {
        let primary_extent = self.primary_extent(area);
        let cross_extent = self.cross_extent(area);
        if primary_extent == 0 || cross_extent == 0 || self.children.is_empty() {
            return Vec::new();
        }

        let sizes = self.normalized_sizes(primary_extent);
        let mut areas = Vec::with_capacity(self.children.len());
        let mut primary_offset = 0u16;

        for (index, size) in sizes.into_iter().enumerate() {
            let start = primary_offset;
            let rect = match self.direction {
                SplitDirection::Horizontal => Rect::new(
                    area.x.saturating_add(start),
                    area.y,
                    size.min(area.width.saturating_sub(start)),
                    area.height,
                ),
                SplitDirection::Vertical => Rect::new(
                    area.x,
                    area.y.saturating_add(start),
                    area.width,
                    size.min(area.height.saturating_sub(start)),
                ),
            };
            areas.push(rect);
            if index + 1 < self.children.len() {
                // Split-bar mode: bar occupies its own column after the child.
                // Border mode: children overlap by 1 at the divider boundary.
                primary_offset = if self.show_split_bar {
                    primary_offset.saturating_add(size).saturating_add(1)
                } else {
                    primary_offset.saturating_add(size.saturating_sub(1))
                };
            }
        }

        areas
    }

    fn divider_rect(&self, child_areas: &[Rect], index: usize) -> Option<Rect> {
        let before = child_areas.get(index)?;
        Some(if self.show_split_bar {
            // Bar lives in its own column/row immediately after the child area.
            match self.direction {
                SplitDirection::Horizontal => Rect::new(
                    before.x.saturating_add(before.width),
                    before.y,
                    1,
                    before.height,
                ),
                SplitDirection::Vertical => Rect::new(
                    before.x,
                    before.y.saturating_add(before.height),
                    before.width,
                    1,
                ),
            }
        } else {
            // Border mode: divider shares the last column/row of the child.
            match self.direction {
                SplitDirection::Horizontal => Rect::new(
                    before.x.saturating_add(before.width.saturating_sub(1)),
                    before.y,
                    1,
                    before.height,
                ),
                SplitDirection::Vertical => Rect::new(
                    before.x,
                    before.y.saturating_add(before.height.saturating_sub(1)),
                    before.width,
                    1,
                ),
            }
        })
    }

    fn divider_hit(&self, area: Rect, column: u16, row: u16) -> Option<usize> {
        let child_areas = self.child_areas(area);
        for index in 0..self.children.len().saturating_sub(1) {
            if !self.is_divider_resizable(index) {
                continue;
            }
            let Some(rect) = self.divider_rect(&child_areas, index) else {
                continue;
            };
            if point_in_rect(column, row, rect) {
                return Some(index);
            }
        }
        None
    }

    fn primary_extent(&self, area: Rect) -> u16 {
        match self.direction {
            SplitDirection::Horizontal => area.width,
            SplitDirection::Vertical => area.height,
        }
    }

    fn cross_extent(&self, area: Rect) -> u16 {
        match self.direction {
            SplitDirection::Horizontal => area.height,
            SplitDirection::Vertical => area.width,
        }
    }

    fn normalized_sizes(&self, primary_extent: u16) -> Vec<u16> {
        if self.children.is_empty() {
            return Vec::new();
        }

        let gap_count = self.children.len().saturating_sub(1) as u16;
        // Split-bar mode: each bar takes its own column, so children share
        // (extent - gap_count) columns between them.
        // Border mode: dividers overlap child boundaries, so children together
        // cover (extent + gap_count) logical columns.
        let target_total = if self.show_split_bar {
            primary_extent.saturating_sub(gap_count)
        } else {
            primary_extent.saturating_add(gap_count)
        };
        let mins: Vec<u16> = self
            .children
            .iter()
            .map(|child| self.primary_size(child.widget.size_hint().min).max(1))
            .collect();
        let mut sizes = if self.split_sizes.len() == self.children.len() {
            self.split_sizes.clone()
        } else {
            self.children
                .iter()
                .map(|child| self.primary_size(child.widget.size_hint().preferred).max(1))
                .collect()
        };

        for (size, &min) in sizes.iter_mut().zip(mins.iter()) {
            *size = (*size).max(min);
        }

        let min_total: u16 = mins.iter().copied().fold(0u16, u16::saturating_add);
        let mut total: u16 = sizes.iter().copied().sum();
        if total < target_total {
            if let Some(last) = sizes.last_mut() {
                *last = last.saturating_add(target_total - total);
            }
        } else if total > target_total {
            let mut excess = total - target_total;
            let use_mins = target_total >= min_total;
            for (size, &min) in sizes.iter_mut().rev().zip(mins.iter().rev()) {
                if excess == 0 {
                    break;
                }
                let floor = if use_mins { min } else { 1 };
                let reducible = size.saturating_sub(floor);
                let reduction = reducible.min(excess);
                *size = size.saturating_sub(reduction);
                excess -= reduction;
            }
        }
        total = sizes.iter().copied().sum();
        if total < target_total {
            if let Some(last) = sizes.last_mut() {
                *last = last.saturating_add(target_total - total);
            }
        }
        sizes
    }

    fn is_divider_resizable(&self, divider_index: usize) -> bool {
        self.allow_divider_resize && divider_index + 1 < self.children.len()
    }

    fn divider_border_type(&self, theme: &Theme) -> BorderType {
        BorderType::from_theme_value(&theme.text_or_default(THEME_BORDER_TYPE, "rounded"))
    }

    fn descendant_split_cells(&self) -> Vec<RenderedSplitCell> {
        let mut cells = Vec::new();
        for child in &self.children {
            if let Some(split) = child.widget.as_any().downcast_ref::<SplitPane<Id>>() {
                cells.extend(split.rendered_split_cells.borrow().iter().copied());
            }
        }
        cells
    }

    fn render_dividers(&self, buf: &mut Buffer, area: Rect, theme: &Theme) {
        let child_areas = self.child_areas(area);

        if self.show_split_bar {
            self.render_split_bars(buf, &child_areas, theme);
        } else {
            self.render_border_dividers(buf, area, &child_areas, theme);
        }
    }

    /// Renders thin `│`/`─` split bars with `THEME_SPLIT_BAR` / `THEME_SPLIT_BAR_HOVER`.
    fn render_split_bars(&self, buf: &mut Buffer, child_areas: &[Rect], theme: &Theme) {
        let bar_colors = theme.fgbg_or_default(THEME_SPLIT_BAR);
        let hover_colors = theme.fgbg_or_default(THEME_SPLIT_BAR_HOVER);

        for index in 0..self.children.len().saturating_sub(1) {
            let Some(divider) = self.divider_rect(child_areas, index) else {
                continue;
            };
            let is_active = self.hovered_divider == Some(index)
                || self.drag.is_some_and(|d| d.divider_index == index);
            let colors = if is_active { hover_colors } else { bar_colors };
            let style = Style::default().fg(colors.fg).bg(colors.bg);
            let symbol = match self.direction {
                SplitDirection::Horizontal => "\u{2502}", // │
                SplitDirection::Vertical => "\u{2500}",   // ─
            };
            match self.direction {
                SplitDirection::Horizontal => {
                    for y in divider.y..divider.y.saturating_add(divider.height) {
                        set_divider_cell(buf, divider.x, y, symbol, style);
                    }
                }
                SplitDirection::Vertical => {
                    for x in divider.x..divider.x.saturating_add(divider.width) {
                        set_divider_cell(buf, x, divider.y, symbol, style);
                    }
                }
            }
        }
        // No rendered_split_cells tracking needed for split-bar mode.
        *self.rendered_split_cells.borrow_mut() = Vec::new();
    }

    /// Renders dividers as border-join symbols (legacy mode, `show_split_bar = false`).
    fn render_border_dividers(
        &self,
        buf: &mut Buffer,
        area: Rect,
        child_areas: &[Rect],
        theme: &Theme,
    ) {
        let border_type = self.divider_border_type(theme);
        let normal = theme.fgbg_or_default(THEME_BORDER);
        let focus = theme.fgbg_or_default(THEME_BORDER_FOCUS);
        let resize = theme.fgbg_or_default(THEME_BORDER_RESIZE);
        let descendant_cells = self.descendant_split_cells();
        let mut rendered_cells = descendant_cells.clone();

        for index in 0..self.children.len().saturating_sub(1) {
            let Some(divider) = self.divider_rect(child_areas, index) else {
                continue;
            };
            let style = if self.hovered_divider == Some(index)
                || self.drag.is_some_and(|drag| drag.divider_index == index)
            {
                Style::default().fg(resize.fg).bg(resize.bg)
            } else if self
                .active_child
                .is_some_and(|active| active == index || active == index + 1)
            {
                Style::default().fg(focus.fg).bg(focus.bg)
            } else {
                Style::default().fg(normal.fg).bg(normal.bg)
            };
            self.render_divider(
                buf,
                divider,
                border_type,
                style,
                &descendant_cells,
                &mut rendered_cells,
            );
        }
        *self.rendered_split_cells.borrow_mut() = rendered_cells;
        let _ = area;
    }

    fn render_divider(
        &self,
        buf: &mut Buffer,
        divider: Rect,
        border_type: BorderType,
        style: Style,
        descendant_cells: &[RenderedSplitCell],
        rendered_cells: &mut Vec<RenderedSplitCell>,
    ) {
        match self.direction {
            SplitDirection::Horizontal => {
                for offset in 0..divider.height {
                    let y = divider.y.saturating_add(offset);
                    let connections = RenderedSplitCell {
                        x: divider.x,
                        y,
                        left: rendered_cell_has_horizontal(
                            descendant_cells,
                            divider.x.saturating_sub(1),
                            y,
                        ),
                        right: rendered_cell_has_horizontal(
                            descendant_cells,
                            divider.x.saturating_add(1),
                            y,
                        ),
                        up: offset > 0,
                        down: offset + 1 < divider.height,
                    };
                    let symbol = if offset == 0 {
                        border_type.vertical_top_join_symbol()
                    } else if offset + 1 == divider.height {
                        border_type.vertical_bottom_join_symbol()
                    } else {
                        select_border_symbol(
                            border_type,
                            connections.left,
                            connections.right,
                            connections.up,
                            connections.down,
                        )
                    };
                    set_divider_cell(buf, divider.x, y, symbol, style);
                    rendered_cells.push(connections);
                }
            }
            SplitDirection::Vertical => {
                for offset in 0..divider.width {
                    let x = divider.x.saturating_add(offset);
                    let connections = RenderedSplitCell {
                        x,
                        y: divider.y,
                        left: offset > 0,
                        right: offset + 1 < divider.width,
                        up: rendered_cell_has_vertical(
                            descendant_cells,
                            x,
                            divider.y.saturating_sub(1),
                        ),
                        down: rendered_cell_has_vertical(
                            descendant_cells,
                            x,
                            divider.y.saturating_add(1),
                        ),
                    };
                    let symbol = if offset == 0 {
                        border_type.horizontal_left_join_symbol()
                    } else if offset + 1 == divider.width {
                        border_type.horizontal_right_join_symbol()
                    } else {
                        select_border_symbol(
                            border_type,
                            connections.left,
                            connections.right,
                            connections.up,
                            connections.down,
                        )
                    };
                    set_divider_cell(buf, x, divider.y, symbol, style);
                    rendered_cells.push(connections);
                }
            }
        }
    }

    fn dispatch_to_active_child(
        &mut self,
        area: Rect,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        let Some(active_child) = self.active_child else {
            return EventResult::Bubble;
        };
        let child_areas = self.child_areas(area);
        let Some(child_area) = child_areas.get(active_child).copied() else {
            return EventResult::Bubble;
        };
        self.children[active_child]
            .widget
            .handle_event(child_area, event, bus)
    }

    fn dispatch_to_hovered_child(
        &mut self,
        area: Rect,
        column: u16,
        row: u16,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        if self.divider_hit(area, column, row).is_some() {
            return EventResult::Bubble;
        }

        let child_areas = self.child_areas(area);
        for (index, child_area) in child_areas.iter().copied().enumerate().rev() {
            if !point_in_rect(column, row, child_area) {
                continue;
            }
            return self.children[index]
                .widget
                .handle_event(child_area, event, bus);
        }
        EventResult::Bubble
    }

    fn focus_next_child(&mut self) -> EventResult {
        if self.children.is_empty() {
            return EventResult::Bubble;
        }

        match self.active_child {
            Some(index) => {
                let Some(next_index) = self.next_focusable_child_index(index) else {
                    return EventResult::Bubble;
                };
                self.active_child = Some(next_index);
                self.sync_child_focus();
                self.children[next_index].widget.focus_first();
                EventResult::Handled
            }
            None => {
                let Some(first_index) = self.first_focusable_child_index() else {
                    return EventResult::Bubble;
                };
                self.active_child = Some(first_index);
                self.sync_child_focus();
                self.children[first_index].widget.focus_first();
                EventResult::Handled
            }
        }
    }

    fn focus_prev_child(&mut self) -> EventResult {
        if self.children.is_empty() {
            return EventResult::Bubble;
        }

        match self.active_child {
            Some(index) => {
                let Some(prev_index) = self.prev_focusable_child_index(index) else {
                    return EventResult::Bubble;
                };
                self.active_child = Some(prev_index);
                self.sync_child_focus();
                self.children[prev_index].widget.focus_last();
                EventResult::Handled
            }
            None => {
                let Some(last_index) = self.last_focusable_child_index() else {
                    return EventResult::Bubble;
                };
                self.active_child = Some(last_index);
                self.sync_child_focus();
                self.children[last_index].widget.focus_last();
                EventResult::Handled
            }
        }
    }

    fn sync_child_focus(&mut self) {
        if self.focused {
            self.active_child = self
                .active_child
                .filter(|&index| {
                    self.children
                        .get(index)
                        .is_some_and(|child| child.widget.can_focus())
                })
                .or_else(|| self.first_focusable_child_index());
        } else if self.active_child.is_some_and(|index| {
            !self
                .children
                .get(index)
                .is_some_and(|child| child.widget.can_focus())
        }) {
            self.active_child = None;
        }

        for (index, child) in self.children.iter_mut().enumerate() {
            child
                .widget
                .set_focused(self.focused && self.active_child == Some(index));
        }
    }

    fn first_focusable_child_index(&self) -> Option<usize> {
        self.children
            .iter()
            .position(|child| child.widget.can_focus())
    }

    fn last_focusable_child_index(&self) -> Option<usize> {
        self.children
            .iter()
            .rposition(|child| child.widget.can_focus())
    }

    fn next_focusable_child_index(&self, current: usize) -> Option<usize> {
        self.children
            .iter()
            .enumerate()
            .skip(current.saturating_add(1))
            .find(|(_, child)| child.widget.can_focus())
            .map(|(index, _)| index)
    }

    fn prev_focusable_child_index(&self, current: usize) -> Option<usize> {
        self.children
            .iter()
            .enumerate()
            .take(current)
            .rfind(|(_, child)| child.widget.can_focus())
            .map(|(index, _)| index)
    }

    fn drag_divider(&mut self, area: Rect, column: u16, row: u16) -> bool {
        let Some(drag) = self.drag else {
            return false;
        };
        let delta = match self.direction {
            SplitDirection::Horizontal => column as i32 - drag.origin_column as i32,
            SplitDirection::Vertical => row as i32 - drag.origin_row as i32,
        };
        // Minimum sizes from the adjacent children's size hints.
        let min_before = self
            .children
            .get(drag.divider_index)
            .map(|c| self.primary_size(c.widget.size_hint().min).max(1))
            .unwrap_or(1);
        let min_after = self
            .children
            .get(drag.divider_index + 1)
            .map(|c| self.primary_size(c.widget.size_hint().min).max(1))
            .unwrap_or(1);

        let new_before = (drag.before_size as i32 + delta).max(min_before as i32) as u16;
        let total = drag.before_size.saturating_add(drag.after_size);
        let max_before = total.saturating_sub(min_after);
        let clamped_before = new_before.min(max_before).max(min_before);
        let new_after = total.saturating_sub(clamped_before);
        if let Some(size) = self.split_sizes.get_mut(drag.divider_index) {
            *size = clamped_before;
        }
        if let Some(size) = self.split_sizes.get_mut(drag.divider_index + 1) {
            *size = new_after;
        }
        self.hovered_divider = Some(drag.divider_index);
        let _ = area;
        true
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for SplitPane<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for SplitPane<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if self.theme_binding.has_override() {
            return;
        }
        for child in &mut self.children {
            child.widget.apply_theme(theme.clone());
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for SplitPane<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        self.sync_child_focus();
    }

    fn can_focus(&self) -> bool {
        self.children.iter().any(|child| child.widget.can_focus())
    }

    fn focus_first(&mut self) {
        self.focused = true;
        self.active_child = self.first_focusable_child_index();
        self.sync_child_focus();
        if let Some(index) = self.active_child {
            self.children[index].widget.focus_first();
        }
    }

    fn focus_last(&mut self) {
        self.focused = true;
        self.active_child = self.last_focusable_child_index();
        self.sync_child_focus();
        if let Some(index) = self.active_child {
            self.children[index].widget.focus_last();
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> HandleEvent for SplitPane<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        match event {
            UiRawEvent::Activate | UiRawEvent::MoveUp | UiRawEvent::MoveDown => {
                self.dispatch_to_active_child(area, event, bus)
            }
            UiRawEvent::ScrollUp { column, row }
            | UiRawEvent::ScrollDown { column, row }
            | UiRawEvent::ScrollLeft { column, row }
            | UiRawEvent::ScrollRight { column, row } => {
                self.dispatch_to_hovered_child(area, column, row, event, bus)
            }
            UiRawEvent::MouseDrag { column, row } => {
                if self.drag_divider(area, column, row) {
                    EventResult::Handled
                } else {
                    self.dispatch_to_hovered_child(area, column, row, event, bus)
                }
            }
            UiRawEvent::MouseUp { column, row } => {
                let was_dragging = self.drag.take().is_some();
                if was_dragging {
                    EventResult::Handled
                } else {
                    self.dispatch_to_hovered_child(area, column, row, event, bus)
                }
            }
            UiRawEvent::MouseMove { column, row } => {
                self.hovered_divider = self.divider_hit(area, column, row);
                if self.hovered_divider.is_some() {
                    return EventResult::Handled;
                }

                let child_areas = self.child_areas(area);
                let mut consumed = false;
                for (index, child_area) in child_areas.iter().copied().enumerate() {
                    let result = self.children[index]
                        .widget
                        .handle_event(child_area, event, bus);
                    consumed |= result.is_consumed() || point_in_rect(column, row, child_area);
                }
                if consumed {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                if let Some(divider_index) = self.divider_hit(area, column, row) {
                    let sizes = self.normalized_sizes(self.primary_extent(area));
                    self.drag = Some(SplitDrag {
                        divider_index,
                        origin_column: column,
                        origin_row: row,
                        before_size: sizes.get(divider_index).copied().unwrap_or(1),
                        after_size: sizes.get(divider_index + 1).copied().unwrap_or(1),
                    });
                    self.hovered_divider = Some(divider_index);
                    return EventResult::Handled;
                }

                let child_areas = self.child_areas(area);
                if let Some(active_child) = self.active_child
                    && let Some(active_area) = child_areas.get(active_child).copied()
                    && !point_in_rect(column, row, active_area)
                {
                    let child_result =
                        self.children[active_child]
                            .widget
                            .handle_event(active_area, event, bus);
                    if child_result != EventResult::Bubble {
                        return child_result;
                    }
                }

                for (index, child_area) in child_areas.iter().copied().enumerate().rev() {
                    if !point_in_rect(column, row, child_area) {
                        continue;
                    }
                    if self.children[index].widget.can_focus() {
                        self.active_child = Some(index);
                        self.sync_child_focus();
                    }
                    return self.children[index]
                        .widget
                        .handle_event(child_area, event, bus);
                }

                EventResult::Bubble
            }
            UiRawEvent::MouseDownRight { column, row } => {
                self.dispatch_to_hovered_child(area, column, row, event, bus)
            }
            UiRawEvent::KeyPress(key) => {
                let child_result = self.dispatch_to_active_child(area, event, bus);
                if child_result != EventResult::Bubble {
                    return child_result;
                }

                if !self.focused {
                    return EventResult::Bubble;
                }

                let hotkey_result = self.handle_hotkey(key, bus);
                if hotkey_result != EventResult::Bubble {
                    return hotkey_result;
                }

                match key.code {
                    KeyCode::Tab if key.modifiers.contains(KeyModifiers::SHIFT) => {
                        self.focus_prev_child()
                    }
                    KeyCode::BackTab => self.focus_prev_child(),
                    KeyCode::Tab => self.focus_next_child(),
                    _ => EventResult::Bubble,
                }
            }
        }
    }

    fn handle_hotkey(&mut self, key: KeyEvent, bus: &mut EventBus) -> EventResult {
        for (index, child) in self.children.iter_mut().enumerate() {
            let result = child.widget.handle_hotkey(key, bus);
            if result != EventResult::Bubble {
                if child.widget.can_focus() {
                    self.active_child = Some(index);
                    self.sync_child_focus();
                }
                return result;
            }
        }
        EventResult::Bubble
    }

    fn handle_action(&mut self, action: &UiAction) {
        for child in &mut self.children {
            child.widget.handle_action(action);
        }
    }

    fn drain_actions(&mut self) -> Vec<UiAction> {
        let mut actions = Vec::new();
        for child in &mut self.children {
            actions.extend(child.widget.drain_actions());
        }
        actions
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for SplitPane<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let theme = self.theme_binding.resolve(&ctx.theme);

        // When showing a split bar, inform children so they can suppress their
        // own resize-corner indicators.
        let child_theme = if self.show_split_bar {
            let mut t = theme.clone();
            t.set(THEME_SPLIT_MANAGED, ThemeValue::Bool(true));
            t
        } else {
            theme.clone()
        };
        let child_ctx = ctx.clone().with_theme(child_theme);
        let child_areas = self.child_areas(area);

        for (index, child_area) in child_areas.iter().copied().enumerate() {
            self.children[index]
                .widget
                .render_with_context(frame, child_area, &child_ctx);
        }

        self.render_dividers(frame.buffer_mut(), area, &theme);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for SplitPane<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        if self.children.is_empty() {
            return crate::traits::SizeHint::fixed(ComponentSize::new(1, 1));
        }

        let gap_count = self.children.len().saturating_sub(1) as u16;

        let size_along = |hint: crate::traits::SizeHint| -> (u16, u16) {
            // (primary preferred, primary min) for this child
            match self.direction {
                SplitDirection::Horizontal => (hint.preferred.width, hint.min.width),
                SplitDirection::Vertical => (hint.preferred.height, hint.min.height),
            }
        };
        let size_cross = |hint: crate::traits::SizeHint| -> (u16, u16) {
            match self.direction {
                SplitDirection::Horizontal => (hint.preferred.height, hint.min.height),
                SplitDirection::Vertical => (hint.preferred.width, hint.min.width),
            }
        };

        let (sum_pref, sum_min, max_cross_pref, max_cross_min) =
            self.children
                .iter()
                .fold((0u16, 0u16, 1u16, 1u16), |(sp, sm, cp, cm), child| {
                    let h = child.widget.size_hint();
                    let (ap, am) = size_along(h.clone());
                    let (xp, xm) = size_cross(h);
                    (
                        sp.saturating_add(ap),
                        sm.saturating_add(am),
                        cp.max(xp),
                        cm.max(xm),
                    )
                });

        let (pref_primary, min_primary) = if self.show_split_bar {
            (
                sum_pref.saturating_add(gap_count),
                sum_min.saturating_add(gap_count),
            )
        } else {
            (
                sum_pref.saturating_sub(gap_count),
                sum_min.saturating_sub(gap_count),
            )
        };

        let (preferred, min) = match self.direction {
            SplitDirection::Horizontal => (
                ComponentSize::new(pref_primary, max_cross_pref),
                ComponentSize::new(min_primary, max_cross_min),
            ),
            SplitDirection::Vertical => (
                ComponentSize::new(max_cross_pref, pref_primary),
                ComponentSize::new(max_cross_min, min_primary),
            ),
        };

        crate::traits::SizeHint::new(min, preferred, None)
    }
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

fn set_divider_cell(buf: &mut Buffer, x: u16, y: u16, symbol: &str, style: Style) {
    if let Some(cell) = buf.cell_mut((x, y)) {
        cell.set_symbol(symbol);
        cell.set_style(style);
    }
}

fn rendered_cell_has_horizontal(cells: &[RenderedSplitCell], x: u16, y: u16) -> bool {
    cells
        .iter()
        .find(|cell| cell.x == x && cell.y == y)
        .is_some_and(|cell| cell.has_horizontal())
}

fn rendered_cell_has_vertical(cells: &[RenderedSplitCell], x: u16, y: u16) -> bool {
    cells
        .iter()
        .find(|cell| cell.x == x && cell.y == y)
        .is_some_and(|cell| cell.has_vertical())
}

fn select_border_symbol(
    border_type: BorderType,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
) -> &'static str {
    match (left, right, up, down) {
        (true, true, true, true) => border_type.cross_symbol(),
        (true, true, false, true) => border_type.vertical_top_join_symbol(),
        (true, true, true, false) => border_type.vertical_bottom_join_symbol(),
        (false, true, true, true) => border_type.horizontal_left_join_symbol(),
        (true, false, true, true) => border_type.horizontal_right_join_symbol(),
        (true, true, false, false) => border_type.horizontal_symbol(),
        (false, false, true, true) => border_type.vertical_symbol(),
        (false, true, false, true) => border_type.top_left_corner_symbol(),
        (true, false, false, true) => border_type.top_right_corner_symbol(),
        (false, true, true, false) => border_type.bottom_left_corner_symbol(),
        (true, false, true, false) => border_type.bottom_right_symbol(),
        (false, true, false, false) | (true, false, false, false) => {
            border_type.horizontal_symbol()
        }
        (false, false, true, false) | (false, false, false, true) => border_type.vertical_symbol(),
        (false, false, false, false) => border_type.horizontal_symbol(),
    }
}
