use ratatui::layout::Rect;

use crate::traits::{ComponentSize, SizeHint};

use super::{Layout, LayoutItem};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlowLayout {
    pub gap_x: u16,
    pub gap_y: u16,
}

impl<Id: Clone + Eq + std::hash::Hash + 'static> Layout<Id> for FlowLayout {
    fn add_child(&mut self, _id: &Id) {}

    fn remove_child(&mut self, _id: &Id) {}

    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)>
    where
        Id: Clone,
    {
        child_areas(area, children, *self)
    }

    fn content_size_hint(&self, children: &[LayoutItem<Id>]) -> SizeHint {
        let gaps = self
            .gap_x
            .saturating_mul(children.len().saturating_sub(1) as u16);
        let min_w = children
            .iter()
            .map(|c| c.size_hint.min.width.max(1))
            .fold(0u16, u16::saturating_add)
            .saturating_add(gaps);
        let pref_w = children
            .iter()
            .map(|c| c.size_hint.preferred.width)
            .fold(0u16, u16::saturating_add)
            .saturating_add(gaps);
        let min_h = children
            .iter()
            .map(|c| c.size_hint.min.height)
            .max()
            .unwrap_or(0);
        let pref_h = children
            .iter()
            .map(|c| c.size_hint.preferred.height)
            .max()
            .unwrap_or(0);
        SizeHint::new(
            ComponentSize::new(min_w, min_h),
            ComponentSize::new(pref_w, pref_h),
            None, // wrapping layout has no meaningful upper bound
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Default for FlowLayout {
    fn default() -> Self {
        Self { gap_x: 1, gap_y: 1 }
    }
}

pub fn child_areas<Id: Clone>(
    area: Rect,
    children: &[LayoutItem<Id>],
    flow: FlowLayout,
) -> Vec<(Id, Rect)> {
    if children.len() == 1 {
        let item = &children[0];
        if area.width == 0 || area.height == 0 {
            return Vec::new();
        }
        return vec![(item.id.clone(), area)];
    }

    let mut cursor_x = area.x;
    let mut cursor_y = area.y;
    let mut row_height = 0u16;
    let mut child_areas = Vec::new();

    for item in children {
        let child_width = resolved_width(item, area.width);
        let child_height = resolved_height(item, area.height);

        if cursor_x > area.x
            && cursor_x.saturating_add(child_width) > area.x.saturating_add(area.width)
        {
            cursor_x = area.x;
            cursor_y = cursor_y
                .saturating_add(row_height)
                .saturating_add(flow.gap_y);
            row_height = 0;
        }

        if cursor_y.saturating_add(child_height) > area.y.saturating_add(area.height) {
            break;
        }

        child_areas.push((
            item.id.clone(),
            Rect::new(cursor_x, cursor_y, child_width, child_height),
        ));
        row_height = row_height.max(child_height);
        cursor_x = cursor_x
            .saturating_add(child_width)
            .saturating_add(flow.gap_x);
    }

    child_areas
}

fn resolved_width<Id>(item: &LayoutItem<Id>, available: u16) -> u16 {
    let preferred = item
        .size_hint
        .max
        .map(|max| item.size_hint.preferred.width.min(max.width))
        .unwrap_or(item.size_hint.preferred.width)
        .max(1);
    let min = item.size_hint.min.width.max(1).min(preferred);
    let clamped = preferred.min(available).max(1);
    if available >= min {
        clamped.max(min)
    } else {
        clamped
    }
}

fn resolved_height<Id>(item: &LayoutItem<Id>, available: u16) -> u16 {
    let preferred = item
        .size_hint
        .max
        .map(|max| item.size_hint.preferred.height.min(max.height))
        .unwrap_or(item.size_hint.preferred.height)
        .max(1);
    let min = item.size_hint.min.height.max(1).min(preferred);
    let clamped = preferred.min(available).max(1);
    if available >= min {
        clamped.max(min)
    } else {
        clamped
    }
}
