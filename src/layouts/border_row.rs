use std::hash::Hash;

use ratatui::layout::Rect;

use crate::traits::WidgetNode;
use crate::traits::{ComponentSize, SizeHint};

use super::{Layout, LayoutItem};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum BorderRowRegion {
    Left,
    Center,
    Right,
}

pub struct BorderRowLayout<Id: Clone + Eq + Hash> {
    pub gap: u16,
    placements: Vec<(Id, BorderRowRegion)>,
    pending_children: Vec<Box<dyn WidgetNode<Id>>>,
}

impl<Id: Clone + Eq + Hash> Default for BorderRowLayout<Id> {
    fn default() -> Self {
        Self {
            gap: 1,
            placements: Vec::new(),
            pending_children: Vec::new(),
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> BorderRowLayout<Id> {
    pub fn add<W: WidgetNode<Id> + 'static>(mut self, region: BorderRowRegion, child: W) -> Self {
        self.set_region(child.widget_id().clone(), region);
        self.pending_children.push(Box::new(child));
        self
    }

    pub fn add_boxed(mut self, region: BorderRowRegion, child: Box<dyn WidgetNode<Id>>) -> Self {
        self.set_region(child.widget_id().clone(), region);
        self.pending_children.push(child);
        self
    }

    pub fn set_region(&mut self, id: Id, region: BorderRowRegion) {
        self.placements.retain(|(placed, _)| placed != &id);
        self.placements.push((id, region));
    }

    fn region_of(&self, id: &Id) -> BorderRowRegion {
        self.placements
            .iter()
            .find(|(placed, _)| placed == id)
            .map(|(_, region)| *region)
            .unwrap_or(BorderRowRegion::Left)
    }
}

impl<Id: Clone + Eq + Hash + 'static> Layout<Id> for BorderRowLayout<Id> {
    fn add_child(&mut self, id: &Id) {
        if self.placements.iter().any(|(placed, _)| placed == id) {
            return;
        }
        self.placements.push((id.clone(), BorderRowRegion::Left));
    }

    fn remove_child(&mut self, id: &Id) {
        self.placements.retain(|(placed, _)| placed != id);
    }

    fn replace_child(&mut self, old_id: &Id, new_id: &Id) {
        if let Some((placed, _)) = self
            .placements
            .iter_mut()
            .find(|(placed, _)| placed == old_id)
        {
            *placed = new_id.clone();
        } else {
            self.add_child(new_id);
        }
    }

    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)>
    where
        Id: Clone,
    {
        if area.width == 0 || area.height == 0 || children.is_empty() {
            return Vec::new();
        }

        let mut left = Vec::new();
        let mut center = Vec::new();
        let mut right = Vec::new();
        for child in children {
            match self.region_of(&child.id) {
                BorderRowRegion::Left => left.push(child),
                BorderRowRegion::Center => center.push(child),
                BorderRowRegion::Right => right.push(child),
            }
        }

        let mut areas = Vec::with_capacity(children.len());
        let left_width = group_width(&left, self.gap);
        let right_width = group_width(&right, self.gap);
        let center_width = group_width(&center, self.gap);

        let mut x = area.x;
        for child in left {
            let width = child.size_hint.preferred.width.min(area.width);
            areas.push((child.id.clone(), Rect::new(x, area.y, width, area.height)));
            x = x.saturating_add(width).saturating_add(self.gap);
        }

        let mut x = area
            .x
            .saturating_add(area.width)
            .saturating_sub(right_width);
        for child in right {
            let width = child.size_hint.preferred.width.min(area.width);
            areas.push((child.id.clone(), Rect::new(x, area.y, width, area.height)));
            x = x.saturating_add(width).saturating_add(self.gap);
        }

        let center_floor = area.x.saturating_add(left_width);
        let center_ceiling = area
            .x
            .saturating_add(area.width)
            .saturating_sub(right_width);
        let ideal_start = area
            .x
            .saturating_add(area.width.saturating_sub(center_width) / 2);
        let mut x = ideal_start.clamp(
            center_floor.min(center_ceiling),
            center_ceiling.saturating_sub(center_width),
        );
        for child in center {
            let width = child.size_hint.preferred.width.min(area.width);
            areas.push((child.id.clone(), Rect::new(x, area.y, width, area.height)));
            x = x.saturating_add(width).saturating_add(self.gap);
        }

        areas
    }

    fn content_size_hint(&self, children: &[LayoutItem<Id>]) -> SizeHint {
        let all_have_max =
            !children.is_empty() && children.iter().all(|c| c.size_hint.max.is_some());
        SizeHint::new(
            ComponentSize::new(
                group_width_from(children, self.gap, |h| h.min.width),
                children
                    .iter()
                    .map(|c| c.size_hint.min.height)
                    .max()
                    .unwrap_or(0),
            ),
            ComponentSize::new(
                group_width(children, self.gap),
                children
                    .iter()
                    .map(|c| c.size_hint.preferred.height)
                    .max()
                    .unwrap_or(0),
            ),
            all_have_max.then(|| {
                ComponentSize::new(
                    group_width_from(children, self.gap, |h| h.max.unwrap().width),
                    children
                        .iter()
                        .map(|c| c.size_hint.max.unwrap().height)
                        .max()
                        .unwrap_or(0),
                )
            }),
        )
    }

    fn take_children(&mut self) -> Vec<Box<dyn WidgetNode<Id>>> {
        std::mem::take(&mut self.pending_children)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn group_width<Id: Clone + Eq + Hash>(
    children: &[impl std::borrow::Borrow<LayoutItem<Id>>],
    gap: u16,
) -> u16 {
    group_width_from(children, gap, |h| h.preferred.width)
}

fn group_width_from<Id: Clone + Eq + Hash>(
    children: &[impl std::borrow::Borrow<LayoutItem<Id>>],
    gap: u16,
    width_of: impl Fn(&SizeHint) -> u16,
) -> u16 {
    let mut width: u16 = 0;
    for (index, child) in children.iter().enumerate() {
        if index > 0 {
            width = width.saturating_add(gap);
        }
        width = width.saturating_add(width_of(&child.borrow().size_hint));
    }
    width
}
