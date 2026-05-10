use ratatui::layout::Rect;

use crate::traits::{ComponentSize, SizeHint};

use super::{Layout, LayoutItem};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlexDirection {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlexJustify {
    Start,
    End,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlexCross {
    Stretch,
    Start,
    End,
    Center,
    Baseline,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlexLayout {
    pub direction: FlexDirection,
    pub gap: u16,
    pub justify: FlexJustify,
    pub cross: FlexCross,
}

impl FlexLayout {
    pub const HORIZONTAL_START: Self = Self {
        direction: FlexDirection::Horizontal,
        gap: 1,
        justify: FlexJustify::Start,
        cross: FlexCross::Center,
    };

    pub const HORIZONTAL_END: Self = Self {
        direction: FlexDirection::Horizontal,
        gap: 1,
        justify: FlexJustify::End,
        cross: FlexCross::Center,
    };

    pub const HORIZONTAL_SPACE_BETWEEN: Self = Self {
        direction: FlexDirection::Horizontal,
        gap: 1,
        justify: FlexJustify::SpaceBetween,
        cross: FlexCross::Center,
    };

    pub const HORIZONTAL_CENTER: Self = Self {
        direction: FlexDirection::Horizontal,
        gap: 1,
        justify: FlexJustify::Center,
        cross: FlexCross::Center,
    };

    pub const HORIZONTAL_SPACE_AROUND: Self = Self {
        direction: FlexDirection::Horizontal,
        gap: 1,
        justify: FlexJustify::SpaceAround,
        cross: FlexCross::Center,
    };

    pub const HORIZONTAL_SPACE_EVENLY: Self = Self {
        direction: FlexDirection::Horizontal,
        gap: 1,
        justify: FlexJustify::SpaceEvenly,
        cross: FlexCross::Center,
    };

    pub const VERTICAL: Self = Self {
        direction: FlexDirection::Vertical,
        gap: 1,
        justify: FlexJustify::Start,
        cross: FlexCross::Stretch,
    };

    pub const VERTICAL_SPACE_BETWEEN: Self = Self {
        direction: FlexDirection::Vertical,
        gap: 1,
        justify: FlexJustify::SpaceBetween,
        cross: FlexCross::Stretch,
    };

    pub const VERTICAL_END: Self = Self {
        direction: FlexDirection::Vertical,
        gap: 1,
        justify: FlexJustify::End,
        cross: FlexCross::Stretch,
    };

    pub const VERTICAL_CENTER: Self = Self {
        direction: FlexDirection::Vertical,
        gap: 1,
        justify: FlexJustify::Center,
        cross: FlexCross::Stretch,
    };

    pub const VERTICAL_SPACE_AROUND: Self = Self {
        direction: FlexDirection::Vertical,
        gap: 1,
        justify: FlexJustify::SpaceAround,
        cross: FlexCross::Stretch,
    };

    pub const VERTICAL_SPACE_EVENLY: Self = Self {
        direction: FlexDirection::Vertical,
        gap: 1,
        justify: FlexJustify::SpaceEvenly,
        cross: FlexCross::Stretch,
    };

    pub fn horizontal_start() -> Self {
        Self::HORIZONTAL_START
    }

    pub fn horizontal_end() -> Self {
        Self::HORIZONTAL_END
    }

    pub fn horizontal_space_between() -> Self {
        Self::HORIZONTAL_SPACE_BETWEEN
    }

    pub fn horizontal_center() -> Self {
        Self::HORIZONTAL_CENTER
    }

    pub fn horizontal_space_around() -> Self {
        Self::HORIZONTAL_SPACE_AROUND
    }

    pub fn horizontal_space_evenly() -> Self {
        Self::HORIZONTAL_SPACE_EVENLY
    }

    pub fn vertical() -> Self {
        Self::VERTICAL
    }

    pub fn vertical_end() -> Self {
        Self::VERTICAL_END
    }

    pub fn vertical_center() -> Self {
        Self::VERTICAL_CENTER
    }

    pub fn vertical_space_around() -> Self {
        Self::VERTICAL_SPACE_AROUND
    }

    pub fn vertical_space_evenly() -> Self {
        Self::VERTICAL_SPACE_EVENLY
    }

    pub fn with_gap(mut self, gap: u16) -> Self {
        self.gap = gap;
        self
    }

    pub fn with_justify(mut self, justify: FlexJustify) -> Self {
        self.justify = justify;
        self
    }

    pub fn with_cross(mut self, cross: FlexCross) -> Self {
        self.cross = cross;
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

    fn content_size_hint(&self, children: &[LayoutItem<Id>]) -> SizeHint {
        content_size_hint(children, *self)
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
                .map(|item| {
                    resolved_cross_size(item, FlexDirection::Horizontal, area.height, flex.cross)
                })
                .collect();
            let total_width = widths.iter().copied().fold(0u16, u16::saturating_add);
            let (start_offset, gap) = axis_distribution(
                flex.justify,
                area.width,
                total_width,
                children.len(),
                flex.gap,
            );
            let mut cursor_x = area.x.saturating_add(start_offset);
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
                let y_offset = cross_offset(area.height, actual_height, flex.cross);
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
            let widths: Vec<u16> = children
                .iter()
                .map(|item| {
                    resolved_cross_size(item, FlexDirection::Vertical, area.width, flex.cross)
                })
                .collect();
            let heights = resolved_primary_sizes(children, area.height, flex.direction);
            let total_height = heights.iter().copied().fold(0u16, u16::saturating_add);
            let (start_offset, gap) = axis_distribution(
                flex.justify,
                area.height,
                total_height,
                children.len(),
                flex.gap,
            );
            let mut cursor_y = area.y.saturating_add(start_offset);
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
                let actual_width = child_width.min(area.width.max(1));
                let x_offset = cross_offset(area.width, actual_width, flex.cross);
                child_areas.push((
                    item.id.clone(),
                    Rect::new(
                        area.x.saturating_add(x_offset),
                        cursor_y,
                        actual_width,
                        actual_height,
                    ),
                ));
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

pub fn content_size_hint<Id>(children: &[LayoutItem<Id>], flex: FlexLayout) -> SizeHint {
    let gaps = flex
        .gap
        .saturating_mul(children.len().saturating_sub(1) as u16);
    let all_have_max = !children.is_empty() && children.iter().all(|c| c.size_hint.max.is_some());

    match flex.direction {
        FlexDirection::Horizontal => {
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
            let max = all_have_max.then(|| {
                ComponentSize::new(
                    children
                        .iter()
                        .map(|c| c.size_hint.max.unwrap().width)
                        .fold(0u16, u16::saturating_add)
                        .saturating_add(gaps),
                    children
                        .iter()
                        .map(|c| c.size_hint.max.unwrap().height)
                        .max()
                        .unwrap_or(0),
                )
            });
            SizeHint::new(
                ComponentSize::new(min_w, min_h),
                ComponentSize::new(pref_w, pref_h),
                max,
            )
        }
        FlexDirection::Vertical => {
            let min_w = children
                .iter()
                .map(|c| c.size_hint.min.width)
                .max()
                .unwrap_or(0);
            let pref_w = children
                .iter()
                .map(|c| c.size_hint.preferred.width)
                .max()
                .unwrap_or(0);
            let min_h = children
                .iter()
                .map(|c| c.size_hint.min.height.max(1))
                .fold(0u16, u16::saturating_add)
                .saturating_add(gaps);
            let pref_h = children
                .iter()
                .map(|c| c.size_hint.preferred.height)
                .fold(0u16, u16::saturating_add)
                .saturating_add(gaps);
            let max = all_have_max.then(|| {
                ComponentSize::new(
                    children
                        .iter()
                        .map(|c| c.size_hint.max.unwrap().width)
                        .max()
                        .unwrap_or(0),
                    children
                        .iter()
                        .map(|c| c.size_hint.max.unwrap().height)
                        .fold(0u16, u16::saturating_add)
                        .saturating_add(gaps),
                )
            });
            SizeHint::new(
                ComponentSize::new(min_w, min_h),
                ComponentSize::new(pref_w, pref_h),
                max,
            )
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

fn resolved_cross_size<Id>(
    item: &LayoutItem<Id>,
    direction: FlexDirection,
    available: u16,
    cross: FlexCross,
) -> u16 {
    match cross {
        FlexCross::Stretch => max_cross_size(item, direction)
            .map(|max| available.min(max))
            .unwrap_or(available.max(1)),
        FlexCross::Start | FlexCross::End | FlexCross::Center | FlexCross::Baseline => {
            preferred_cross_size(item, direction).min(available.max(1))
        }
    }
}

fn max_cross_size<Id>(item: &LayoutItem<Id>, direction: FlexDirection) -> Option<u16> {
    item.size_hint.max.map(|max| match direction {
        FlexDirection::Horizontal => max.height.max(1),
        FlexDirection::Vertical => max.width.max(1),
    })
}

fn cross_offset(available: u16, actual: u16, cross: FlexCross) -> u16 {
    match cross {
        FlexCross::Stretch | FlexCross::Start | FlexCross::Baseline => 0,
        FlexCross::End => available.saturating_sub(actual),
        FlexCross::Center => available.saturating_sub(actual) / 2,
    }
}

fn axis_distribution(
    justify: FlexJustify,
    available: u16,
    total_size: u16,
    child_count: usize,
    default_gap: u16,
) -> (u16, u16) {
    if child_count == 0 {
        return (0, 0);
    }

    match justify {
        FlexJustify::Start => (0, default_gap),
        FlexJustify::End => {
            let occupied = total_size
                .saturating_add(default_gap.saturating_mul(child_count.saturating_sub(1) as u16));
            (available.saturating_sub(occupied), default_gap)
        }
        FlexJustify::Center => {
            let occupied = total_size
                .saturating_add(default_gap.saturating_mul(child_count.saturating_sub(1) as u16));
            (available.saturating_sub(occupied) / 2, default_gap)
        }
        FlexJustify::SpaceBetween => {
            if child_count <= 1 || available <= total_size {
                (0, 0)
            } else {
                (
                    0,
                    available.saturating_sub(total_size) / (child_count.saturating_sub(1) as u16),
                )
            }
        }
        FlexJustify::SpaceAround => {
            if available <= total_size {
                (0, 0)
            } else {
                let slot = available.saturating_sub(total_size) / (child_count as u16);
                (slot / 2, slot)
            }
        }
        FlexJustify::SpaceEvenly => {
            if available <= total_size {
                (0, 0)
            } else {
                let slot = available.saturating_sub(total_size) / (child_count as u16 + 1);
                (slot, slot)
            }
        }
    }
}
