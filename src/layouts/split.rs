use std::any::Any;
use std::cell::RefCell;
use std::hash::Hash;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::layouts::Layout;
use crate::themes::Theme;
use crate::traits::{ComponentSize, SizeHint, WidgetNode};

use super::LayoutItem;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplitDirection {
    Horizontal,
    Vertical,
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

pub struct SplitLayout<Id: Clone + Eq + Hash + 'static> {
    direction: SplitDirection,
    child_ids: Vec<Id>,
    split_sizes: Vec<u16>,
    hovered_divider: Option<usize>,
    drag: Option<SplitDrag>,
    allow_divider_resize: bool,
    pending_children: Vec<Box<dyn WidgetNode<Id>>>,
    rendered_split_cells: RefCell<Vec<RenderedSplitCell>>,
}

impl<Id: Clone + Eq + Hash + 'static> SplitLayout<Id> {
    const DIVIDER_GAP: u16 = 1;

    pub fn new(direction: SplitDirection) -> Self {
        Self {
            direction,
            child_ids: Vec::new(),
            split_sizes: Vec::new(),
            hovered_divider: None,
            drag: None,
            allow_divider_resize: true,
            pending_children: Vec::new(),
            rendered_split_cells: RefCell::new(Vec::new()),
        }
    }

    pub fn horizontal() -> Self {
        Self::new(SplitDirection::Horizontal)
    }

    pub fn vertical() -> Self {
        Self::new(SplitDirection::Vertical)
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
        let index = self.pending_children.len();
        if self.split_sizes.len() <= index {
            self.split_sizes
                .push(self.primary_size(child.size_hint().preferred).max(1));
        }
        self.pending_children.push(Box::new(child));
        self
    }

    pub fn add_boxed(mut self, child: Box<dyn WidgetNode<Id>>) -> Self {
        let index = self.pending_children.len();
        if self.split_sizes.len() <= index {
            self.split_sizes
                .push(self.primary_size(child.size_hint().preferred).max(1));
        }
        self.pending_children.push(child);
        self
    }

    pub fn rendered_split_cells(&self) -> Vec<(u16, u16, bool, bool)> {
        self.rendered_split_cells
            .borrow()
            .iter()
            .map(|cell| (cell.x, cell.y, cell.has_horizontal(), cell.has_vertical()))
            .collect()
    }

    fn primary_size(&self, size: ComponentSize) -> u16 {
        match self.direction {
            SplitDirection::Horizontal => size.width,
            SplitDirection::Vertical => size.height,
        }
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

    fn normalized_sizes(&self, primary_extent: u16, children: &[LayoutItem<Id>]) -> Vec<u16> {
        if children.is_empty() {
            return Vec::new();
        }

        let target_total = primary_extent.saturating_sub(
            children
                .len()
                .saturating_sub(1)
                .try_into()
                .unwrap_or(u16::MAX)
                .saturating_mul(Self::DIVIDER_GAP),
        );
        let mins = self.min_primary_sizes(children);
        let maxes = self.max_primary_sizes(children);
        let mut sizes = if self.split_sizes.len() == children.len() {
            self.split_sizes.clone()
        } else {
            children
                .iter()
                .map(|child| self.preferred_primary_size(child))
                .collect()
        };

        for ((size, min), max) in sizes
            .iter_mut()
            .zip(mins.iter().copied())
            .zip(maxes.iter().copied())
        {
            *size = (*size).max(1).max(min);
            if let Some(max) = max {
                *size = (*size).min(max.max(min));
            }
        }

        let min_total = mins.iter().copied().fold(0u16, u16::saturating_add);

        let total = sizes.iter().copied().fold(0u16, u16::saturating_add);
        if total < target_total {
            let mut shortfall = target_total - total;
            while shortfall > 0 {
                let mut grew_any = false;
                for (size, max) in sizes.iter_mut().zip(maxes.iter().copied()) {
                    if shortfall == 0 {
                        break;
                    }
                    let ceiling = max.unwrap_or(u16::MAX);
                    if *size < ceiling {
                        *size = size.saturating_add(1);
                        shortfall = shortfall.saturating_sub(1);
                        grew_any = true;
                    }
                }
                if !grew_any {
                    break;
                }
            }
        } else if total > target_total {
            let mut excess = total - target_total;
            for (size, min) in sizes.iter_mut().rev().zip(mins.iter().rev().copied()) {
                if excess == 0 {
                    break;
                }
                let reducible_floor = if target_total >= min_total { min } else { 1 };
                let reducible = size.saturating_sub(reducible_floor);
                let reduction = reducible.min(excess);
                *size = size.saturating_sub(reduction);
                excess -= reduction;
            }
        }
        let total = sizes.iter().copied().fold(0u16, u16::saturating_add);
        if total < target_total {
            let mut shortfall = target_total - total;
            while shortfall > 0 {
                let mut grew_any = false;
                for (size, max) in sizes.iter_mut().zip(maxes.iter().copied()) {
                    if shortfall == 0 {
                        break;
                    }
                    let ceiling = max.unwrap_or(u16::MAX);
                    if *size < ceiling {
                        *size = size.saturating_add(1);
                        shortfall = shortfall.saturating_sub(1);
                        grew_any = true;
                    }
                }
                if !grew_any {
                    break;
                }
            }
        }
        sizes
    }

    fn min_primary_sizes(&self, children: &[LayoutItem<Id>]) -> Vec<u16> {
        children
            .iter()
            .map(|child| {
                let preferred = self.preferred_primary_size(child);
                let min = self.primary_size(child.size_hint.min).max(1);
                min.min(preferred)
            })
            .collect()
    }

    fn max_primary_sizes(&self, children: &[LayoutItem<Id>]) -> Vec<Option<u16>> {
        children
            .iter()
            .map(|child| child.size_hint.max.map(|max| self.primary_size(max).max(1)))
            .collect()
    }

    fn preferred_primary_size(&self, child: &LayoutItem<Id>) -> u16 {
        let preferred = self.primary_size(child.size_hint.preferred).max(1);
        let max = child
            .size_hint
            .max
            .map(|max| self.primary_size(max).max(1))
            .unwrap_or(preferred);
        preferred.min(max)
    }

    fn child_rects(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<Rect> {
        let primary_extent = self.primary_extent(area);
        let cross_extent = self.cross_extent(area);
        if primary_extent == 0 || cross_extent == 0 || children.is_empty() {
            return Vec::new();
        }

        let sizes = self.normalized_sizes(primary_extent, children);
        let mut areas = Vec::with_capacity(children.len());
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
            if index + 1 < children.len() {
                primary_offset = primary_offset
                    .saturating_add(size)
                    .saturating_add(Self::DIVIDER_GAP);
            }
        }

        areas
    }

    fn divider_rect(&self, child_areas: &[Rect], index: usize) -> Option<Rect> {
        let before = child_areas.get(index)?;
        let after = child_areas.get(index + 1)?;
        Some(match self.direction {
            SplitDirection::Horizontal => Rect::new(
                before.x.saturating_add(before.width),
                before.y,
                after
                    .x
                    .saturating_sub(before.x.saturating_add(before.width))
                    .max(1),
                before.height,
            ),
            SplitDirection::Vertical => Rect::new(
                before.x,
                before.y.saturating_add(before.height),
                before.width,
                after
                    .y
                    .saturating_sub(before.y.saturating_add(before.height))
                    .max(1),
            ),
        })
    }

    fn divider_hit(
        &self,
        area: Rect,
        children: &[LayoutItem<Id>],
        column: u16,
        row: u16,
    ) -> Option<usize> {
        let child_areas = self.child_rects(area, children);
        for index in 0..children.len().saturating_sub(1) {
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

    fn is_divider_resizable(&self, divider_index: usize) -> bool {
        self.allow_divider_resize && divider_index + 1 < self.child_ids.len()
    }

    fn drag_divider(
        &mut self,
        area: Rect,
        children: &[LayoutItem<Id>],
        column: u16,
        row: u16,
    ) -> bool {
        let Some(drag) = self.drag else {
            return false;
        };
        let mins = self.min_primary_sizes(children);
        let primary_extent = self.primary_extent(area);
        let target_total = primary_extent.saturating_sub(
            children
                .len()
                .saturating_sub(1)
                .try_into()
                .unwrap_or(u16::MAX)
                .saturating_mul(Self::DIVIDER_GAP),
        );
        let min_total = mins.iter().copied().fold(0u16, u16::saturating_add);
        let enforce_mins = target_total >= min_total;
        let delta = match self.direction {
            SplitDirection::Horizontal => column as i32 - drag.origin_column as i32,
            SplitDirection::Vertical => row as i32 - drag.origin_row as i32,
        };
        let new_before = (drag.before_size as i32 + delta).max(1) as u16;
        let total = drag.before_size.saturating_add(drag.after_size);
        let min_before = if enforce_mins {
            mins.get(drag.divider_index).copied().unwrap_or(1)
        } else {
            1
        };
        let min_after = if enforce_mins {
            mins.get(drag.divider_index + 1).copied().unwrap_or(1)
        } else {
            1
        };
        let maxes = self.max_primary_sizes(children);
        let pane_max_before = maxes
            .get(drag.divider_index)
            .copied()
            .flatten()
            .unwrap_or(total);
        let pane_max_after = maxes
            .get(drag.divider_index + 1)
            .copied()
            .flatten()
            .unwrap_or(total);
        let max_before = total.saturating_sub(min_after).min(pane_max_before);
        let min_before_from_after_max = total.saturating_sub(pane_max_after);
        let clamped_before = new_before
            .max(min_before)
            .max(min_before_from_after_max)
            .min(max_before);
        let new_after = total.saturating_sub(clamped_before);
        if let Some(size) = self.split_sizes.get_mut(drag.divider_index) {
            *size = clamped_before;
        }
        if let Some(size) = self.split_sizes.get_mut(drag.divider_index + 1) {
            *size = new_after;
        }
        self.hovered_divider = Some(drag.divider_index);
        true
    }
}

impl<Id: Clone + Eq + Hash + 'static> Layout<Id> for SplitLayout<Id> {
    fn add_child(&mut self, id: &Id) {
        let index = self.child_ids.len();
        self.child_ids.push(id.clone());
        if self.split_sizes.len() <= index {
            self.split_sizes.push(1);
        }
    }

    fn remove_child(&mut self, id: &Id) {
        if let Some(index) = self.child_ids.iter().position(|child_id| child_id == id) {
            self.child_ids.remove(index);
            if index < self.split_sizes.len() {
                self.split_sizes.remove(index);
            }
        }
    }

    fn replace_child(&mut self, old_id: &Id, new_id: &Id) {
        if let Some(index) = self
            .child_ids
            .iter()
            .position(|child_id| child_id == old_id)
        {
            self.child_ids[index] = new_id.clone();
        } else {
            self.add_child(new_id);
        }
    }

    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)>
    where
        Id: Clone,
    {
        let rects = self.child_rects(area, children);
        children
            .iter()
            .zip(rects)
            .map(|(child, rect)| (child.id.clone(), rect))
            .collect()
    }

    fn content_size_hint(&self, children: &[LayoutItem<Id>]) -> SizeHint {
        if children.is_empty() {
            let s = ComponentSize::new(1, 1);
            return SizeHint::new(s, s, None);
        }
        let dividers: u16 = children
            .len()
            .saturating_sub(1)
            .try_into()
            .unwrap_or(u16::MAX);
        let gap = dividers.saturating_mul(Self::DIVIDER_GAP);
        match self.direction {
            SplitDirection::Horizontal => SizeHint::new(
                ComponentSize::new(
                    children
                        .iter()
                        .map(|c| c.size_hint.min.width.max(1))
                        .fold(0u16, u16::saturating_add)
                        .saturating_add(gap),
                    children
                        .iter()
                        .map(|c| c.size_hint.min.height)
                        .max()
                        .unwrap_or(1),
                ),
                ComponentSize::new(
                    children
                        .iter()
                        .map(|c| c.size_hint.preferred.width)
                        .fold(0u16, u16::saturating_add)
                        .saturating_add(gap),
                    children
                        .iter()
                        .map(|c| c.size_hint.preferred.height)
                        .max()
                        .unwrap_or(1),
                ),
                None,
            ),
            SplitDirection::Vertical => SizeHint::new(
                ComponentSize::new(
                    children
                        .iter()
                        .map(|c| c.size_hint.min.width)
                        .max()
                        .unwrap_or(1),
                    children
                        .iter()
                        .map(|c| c.size_hint.min.height.max(1))
                        .fold(0u16, u16::saturating_add)
                        .saturating_add(gap),
                ),
                ComponentSize::new(
                    children
                        .iter()
                        .map(|c| c.size_hint.preferred.width)
                        .max()
                        .unwrap_or(1),
                    children
                        .iter()
                        .map(|c| c.size_hint.preferred.height)
                        .fold(0u16, u16::saturating_add)
                        .saturating_add(gap),
                ),
                None,
            ),
        }
    }

    fn mouse_down(
        &mut self,
        area: Rect,
        children: &[LayoutItem<Id>],
        column: u16,
        row: u16,
    ) -> bool {
        let Some(divider_index) = self.divider_hit(area, children, column, row) else {
            return false;
        };
        let sizes = self.normalized_sizes(self.primary_extent(area), children);
        self.drag = Some(SplitDrag {
            divider_index,
            origin_column: column,
            origin_row: row,
            before_size: sizes.get(divider_index).copied().unwrap_or(1),
            after_size: sizes.get(divider_index + 1).copied().unwrap_or(1),
        });
        self.hovered_divider = Some(divider_index);
        true
    }

    fn mouse_drag(
        &mut self,
        area: Rect,
        children: &[LayoutItem<Id>],
        column: u16,
        row: u16,
    ) -> bool {
        self.drag_divider(area, children, column, row)
    }

    fn mouse_move(
        &mut self,
        area: Rect,
        children: &[LayoutItem<Id>],
        column: u16,
        row: u16,
    ) -> bool {
        self.hovered_divider = self.divider_hit(area, children, column, row);
        self.hovered_divider.is_some()
    }

    fn mouse_up(
        &mut self,
        _area: Rect,
        _children: &[LayoutItem<Id>],
        _column: u16,
        _row: u16,
    ) -> bool {
        self.drag.take().is_some()
    }

    fn render_overlay(
        &self,
        _area: Rect,
        _children: &[LayoutItem<Id>],
        _widgets: &[&dyn WidgetNode<Id>],
        _buf: &mut Buffer,
        _theme: &Theme,
    ) {
        self.rendered_split_cells.borrow_mut().clear();
    }

    fn take_children(&mut self) -> Vec<Box<dyn WidgetNode<Id>>> {
        std::mem::take(&mut self.pending_children)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}
