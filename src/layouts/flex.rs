use ratatui::layout::Rect;

use crate::traits::ComponentSize;

use super::{Layout, LayoutItem};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlexDirection {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlexJustify {
    Start,
    SpaceBetween,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlexLayout {
    pub direction: FlexDirection,
    pub gap: u16,
    pub justify: FlexJustify,
}

impl FlexLayout {
    pub const HORIZONTAL: Self = Self {
        direction: FlexDirection::Horizontal,
        gap: 1,
        justify: FlexJustify::Start,
    };

    pub const HORIZONTAL_SPACE_BETWEEN: Self = Self {
        direction: FlexDirection::Horizontal,
        gap: 1,
        justify: FlexJustify::SpaceBetween,
    };

    pub const VERTICAL: Self = Self {
        direction: FlexDirection::Vertical,
        gap: 1,
        justify: FlexJustify::Start,
    };

    pub const VERTICAL_SPACE_BETWEEN: Self = Self {
        direction: FlexDirection::Vertical,
        gap: 1,
        justify: FlexJustify::SpaceBetween,
    };

    pub fn horizontal() -> Self {
        Self::HORIZONTAL
    }

    pub fn vertical() -> Self {
        Self::VERTICAL
    }

    pub fn with_gap(mut self, gap: u16) -> Self {
        self.gap = gap;
        self
    }

    pub fn with_justify(mut self, justify: FlexJustify) -> Self {
        self.justify = justify;
        self
    }
}

impl<Id: Clone + Eq + std::hash::Hash + 'static> Layout<Id> for FlexLayout {
    fn add_child(&mut self, _id: &Id) {}

    fn remove_child(&mut self, _id: &Id) {}

    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)>
    where
        Id: Clone,
    {
        child_areas(area, children, *self)
    }

    fn preferred_size(&self, children: &[LayoutItem<Id>]) -> ComponentSize {
        preferred_size(children, *self)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

pub fn child_areas<Id: Clone>(
    area: Rect,
    children: &[LayoutItem<Id>],
    flex: FlexLayout,
) -> Vec<(Id, Rect)> {
    let mut child_areas = Vec::new();

    match flex.direction {
        FlexDirection::Horizontal => {
            let widths = resolved_primary_sizes(children, area.width, flex.direction);
            let heights: Vec<u16> = children
                .iter()
                .map(|item| preferred_cross_size(item, FlexDirection::Horizontal).min(area.height.max(1)))
                .collect();
            let total_width = widths.iter().copied().fold(0u16, u16::saturating_add);
            let gap = gap_for_axis(flex.justify, area.width, total_width, children.len(), flex.gap);
            let mut cursor_x = area.x;
            let area_end = area.x.saturating_add(area.width);
            for ((child_width, child_height), item) in widths
                .into_iter()
                .zip(heights.into_iter())
                .zip(children.iter())
            {
                let remaining_width = area_end.saturating_sub(cursor_x);
                if remaining_width == 0 {
                    break;
                }
                let actual_width = child_width.min(remaining_width);
                let actual_height = child_height.min(area.height.max(1));
                let y_offset = area.height.saturating_sub(actual_height) / 2;
                child_areas.push((
                    item.id.clone(),
                    Rect::new(
                        cursor_x,
                        area.y.saturating_add(y_offset),
                        actual_width,
                        actual_height,
                    ),
                ));
                cursor_x = cursor_x.saturating_add(actual_width);
                let remaining_after_child = area_end.saturating_sub(cursor_x);
                if remaining_after_child == 0 {
                    break;
                }
                cursor_x = cursor_x.saturating_add(gap.min(remaining_after_child));
            }
        }
        FlexDirection::Vertical => {
            let widths: Vec<u16> = children.iter().map(|_| area.width.max(1)).collect();
            let heights = resolved_primary_sizes(children, area.height, flex.direction);
            let total_height = heights.iter().copied().fold(0u16, u16::saturating_add);
            let gap = gap_for_axis(flex.justify, area.height, total_height, children.len(), flex.gap);
            let mut cursor_y = area.y;
            let area_end = area.y.saturating_add(area.height);
            for ((child_width, child_height), item) in widths
                .into_iter()
                .zip(heights.into_iter())
                .zip(children.iter())
            {
                let remaining_height = area_end.saturating_sub(cursor_y);
                if remaining_height == 0 {
                    break;
                }
                let actual_height = child_height.min(remaining_height);
                child_areas.push((item.id.clone(), Rect::new(area.x, cursor_y, child_width, actual_height)));
                cursor_y = cursor_y.saturating_add(actual_height);
                let remaining_after_child = area_end.saturating_sub(cursor_y);
                if remaining_after_child == 0 {
                    break;
                }
                cursor_y = cursor_y.saturating_add(gap.min(remaining_after_child));
            }
        }
    }

    child_areas
}

pub fn preferred_size<Id>(children: &[LayoutItem<Id>], flex: FlexLayout) -> ComponentSize {
    match flex.direction {
        FlexDirection::Horizontal => {
            let mut width = 0u16;
            let mut height = 0u16;
            for item in children {
                let size = item.size_hint.preferred;
                width = width.saturating_add(size.width);
                height = height.max(size.height);
            }
            if !children.is_empty() {
                width = width.saturating_add(flex.gap.saturating_mul(children.len().saturating_sub(1) as u16));
            }
            ComponentSize::new(width, height)
        }
        FlexDirection::Vertical => {
            let mut width = 0u16;
            let mut height = 0u16;
            for item in children {
                let size = item.size_hint.preferred;
                width = width.max(size.width);
                height = height.saturating_add(size.height);
            }
            if !children.is_empty() {
                height = height.saturating_add(flex.gap.saturating_mul(children.len().saturating_sub(1) as u16));
            }
            ComponentSize::new(width, height)
        }
    }
}

fn resolved_primary_sizes<Id>(
    children: &[LayoutItem<Id>],
    available: u16,
    direction: FlexDirection,
) -> Vec<u16> {
    let mut sizes: Vec<u16> = children
        .iter()
        .map(|item| preferred_primary_size(item, direction))
        .collect();
    let mins: Vec<u16> = children
        .iter()
        .map(|item| min_primary_size(item, direction))
        .collect();
    let mut total = sizes.iter().copied().fold(0u16, u16::saturating_add);

    if total <= available {
        return sizes;
    }

    let mut overflow = total.saturating_sub(available);
    while overflow > 0 {
        let mut reduced_any = false;
        for (size, min) in sizes.iter_mut().zip(mins.iter().copied()) {
            if overflow == 0 {
                break;
            }
            if *size > min {
                *size = size.saturating_sub(1);
                overflow = overflow.saturating_sub(1);
                reduced_any = true;
            }
        }
        if !reduced_any {
            break;
        }
        total = sizes.iter().copied().fold(0u16, u16::saturating_add);
        if total <= available {
            break;
        }
    }

    sizes
}

fn preferred_primary_size<Id>(item: &LayoutItem<Id>, direction: FlexDirection) -> u16 {
    let preferred = match direction {
        FlexDirection::Horizontal => item.size_hint.preferred.width.max(1),
        FlexDirection::Vertical => item.size_hint.preferred.height.max(1),
    };
    preferred.min(max_primary_size(item, direction).unwrap_or(preferred))
}

fn min_primary_size<Id>(item: &LayoutItem<Id>, direction: FlexDirection) -> u16 {
    let preferred = preferred_primary_size(item, direction);
    match direction {
        FlexDirection::Horizontal => item.size_hint.min.width.max(1).min(preferred),
        FlexDirection::Vertical => item.size_hint.min.height.max(1).min(preferred),
    }
}

fn max_primary_size<Id>(item: &LayoutItem<Id>, direction: FlexDirection) -> Option<u16> {
    item.size_hint.max.map(|max| match direction {
        FlexDirection::Horizontal => max.width.max(1),
        FlexDirection::Vertical => max.height.max(1),
    })
}

fn preferred_cross_size<Id>(item: &LayoutItem<Id>, direction: FlexDirection) -> u16 {
    let preferred = match direction {
        FlexDirection::Horizontal => item.size_hint.preferred.height.max(1),
        FlexDirection::Vertical => item.size_hint.preferred.width.max(1),
    };
    let max = item.size_hint.max.map(|max| match direction {
        FlexDirection::Horizontal => max.height.max(1),
        FlexDirection::Vertical => max.width.max(1),
    });
    preferred.min(max.unwrap_or(preferred))
}

fn gap_for_axis(
    justify: FlexJustify,
    available: u16,
    total_size: u16,
    child_count: usize,
    default_gap: u16,
) -> u16 {
    match justify {
        FlexJustify::Start => default_gap,
        FlexJustify::SpaceBetween => {
            if child_count <= 1 || available <= total_size {
                0
            } else {
                available.saturating_sub(total_size) / (child_count.saturating_sub(1) as u16)
            }
        }
    }
}
