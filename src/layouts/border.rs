use std::collections::HashMap;
use std::hash::Hash;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::themes::{THEME_BORDER, THEME_BORDER_RESIZE, Theme};
use crate::traits::WidgetNode;
use crate::traits::{ComponentSize, SizeHint};

use super::{Layout, LayoutItem, splitter_hit_horizontal, splitter_hit_vertical};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum BorderRegion {
    North,
    South,
    East,
    West,
    Center,
}

pub struct BorderLayout<Id: Clone + Eq + Hash> {
    pub gap_x: u16,
    pub gap_y: u16,
    placements: Vec<(Id, BorderRegion)>,
    auto_regions: Vec<BorderRegion>,
    region_sizes: HashMap<BorderRegion, u16>,
    resize_configs: HashMap<BorderRegion, ResizeConfig>,
    hover_resize: Option<BorderRegion>,
    active_resize: Option<BorderRegion>,
    pending_children: Vec<Box<dyn WidgetNode<Id>>>,
}

#[derive(Clone, Copy, Debug)]
struct ResizeConfig {
    min: u16,
    max: Option<u16>,
}

#[derive(Clone, Copy, Debug)]
struct BorderGeometry {
    north: Option<Rect>,
    south: Option<Rect>,
    west: Option<Rect>,
    east: Option<Rect>,
    center: Option<Rect>,
}

impl<Id: Clone + Eq + Hash> Default for BorderLayout<Id> {
    fn default() -> Self {
        Self {
            gap_x: 0,
            gap_y: 0,
            placements: Vec::new(),
            auto_regions: vec![
                BorderRegion::West,
                BorderRegion::Center,
                BorderRegion::East,
                BorderRegion::North,
                BorderRegion::South,
            ],
            region_sizes: HashMap::new(),
            resize_configs: HashMap::new(),
            hover_resize: None,
            active_resize: None,
            pending_children: Vec::new(),
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> BorderLayout<Id> {
    pub fn add<W: WidgetNode<Id> + 'static>(mut self, region: BorderRegion, child: W) -> Self {
        self.set_region(child.widget_id().clone(), region);
        self.pending_children.push(Box::new(child));
        self
    }

    pub fn add_boxed(mut self, region: BorderRegion, child: Box<dyn WidgetNode<Id>>) -> Self {
        self.set_region(child.widget_id().clone(), region);
        self.pending_children.push(child);
        self
    }

    pub fn add_north<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::North, child)
    }

    pub fn add_top<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::North, child)
    }

    pub fn add_south<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::South, child)
    }

    pub fn add_bottom<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::South, child)
    }

    pub fn add_west<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::West, child)
    }

    pub fn add_left<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::West, child)
    }

    pub fn add_east<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::East, child)
    }

    pub fn add_right<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::East, child)
    }

    pub fn add_center<W: WidgetNode<Id> + 'static>(self, child: W) -> Self {
        self.add(BorderRegion::Center, child)
    }

    pub fn with_auto_regions<I>(mut self, regions: I) -> Self
    where
        I: IntoIterator<Item = BorderRegion>,
    {
        self.auto_regions = regions.into_iter().collect();
        self
    }

    pub fn with_resizable(mut self, region: BorderRegion, min: u16, max: Option<u16>) -> Self {
        self.resize_configs
            .insert(region, ResizeConfig { min, max });
        self
    }

    pub fn place(mut self, id: Id, region: BorderRegion) -> Self {
        self.set_region(id, region);
        self
    }

    pub fn set_region(&mut self, id: Id, region: BorderRegion) {
        self.placements.retain(|(placed, _)| placed != &id);
        self.placements.push((id, region));
    }

    pub fn sync_children(&mut self, child_ids: Vec<Id>) {
        self.placements
            .retain(|(id, _)| child_ids.iter().any(|child_id| child_id == id));
        for child_id in child_ids {
            self.add_child(&child_id);
        }
    }

    pub fn add_child(&mut self, id: &Id) {
        if self.placements.iter().any(|(placed, _)| placed == id) {
            return;
        }
        if let Some(region) = next_auto_region(&self.placements, &self.auto_regions) {
            self.placements.push((id.clone(), region));
        }
    }

    pub fn remove_child(&mut self, id: &Id) {
        self.placements.retain(|(placed, _)| placed != id);
    }

    pub fn replace_child(&mut self, old_id: &Id, new_id: &Id) {
        if let Some((_, region)) = self
            .placements
            .iter_mut()
            .find(|(placed, _)| placed == old_id)
        {
            *region = *region;
        }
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

    pub fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)> {
        let geometry = self.geometry(area, children);
        let mut areas = Vec::with_capacity(children.len());
        if let Some(item) = region_item(children, &self.placements, BorderRegion::North)
            && let Some(rect) = geometry.north
        {
            areas.push((item.id.clone(), rect));
        }
        if let Some(item) = region_item(children, &self.placements, BorderRegion::South)
            && let Some(rect) = geometry.south
        {
            areas.push((item.id.clone(), rect));
        }
        if let Some(item) = region_item(children, &self.placements, BorderRegion::West)
            && let Some(rect) = geometry.west
        {
            areas.push((item.id.clone(), rect));
        }
        if let Some(item) = region_item(children, &self.placements, BorderRegion::East)
            && let Some(rect) = geometry.east
        {
            areas.push((item.id.clone(), rect));
        }
        if let Some(item) = region_item(children, &self.placements, BorderRegion::Center)
            .or_else(|| first_unplaced(children, &self.placements))
            && let Some(rect) = geometry.center
        {
            areas.push((item.id.clone(), rect));
        }
        areas
    }

    fn geometry(&self, area: Rect, children: &[LayoutItem<Id>]) -> BorderGeometry {
        if area.width == 0 || area.height == 0 {
            return BorderGeometry {
                north: None,
                south: None,
                west: None,
                east: None,
                center: None,
            };
        }

        let north = region_item(children, &self.placements, BorderRegion::North);
        let south = region_item(children, &self.placements, BorderRegion::South);
        let west = region_item(children, &self.placements, BorderRegion::West);
        let east = region_item(children, &self.placements, BorderRegion::East);
        let center = region_item(children, &self.placements, BorderRegion::Center)
            .or_else(|| first_unplaced(children, &self.placements));

        let north_height = north
            .map(|item| {
                self.region_extent(
                    BorderRegion::North,
                    item.size_hint.preferred.height,
                    area.height,
                )
            })
            .unwrap_or(0);
        let south_height = south
            .map(|item| {
                self.region_extent(
                    BorderRegion::South,
                    item.size_hint.preferred.height,
                    area.height.saturating_sub(north_height),
                )
            })
            .unwrap_or(0);

        let mut middle_y = area.y;
        let mut middle_height = area.height;
        let mut north_rect = None;
        let mut south_rect = None;
        let mut west_rect = None;
        let mut east_rect = None;
        let mut center_rect = None;

        if north.is_some() {
            north_rect = Some(Rect::new(area.x, area.y, area.width, north_height));
            middle_y = middle_y.saturating_add(north_height);
            middle_height = middle_height.saturating_sub(north_height);
            let gap = self.vertical_gap(
                BorderRegion::North,
                center.is_some() || west.is_some() || east.is_some(),
                middle_height,
            );
            middle_y = middle_y.saturating_add(gap);
            middle_height = middle_height.saturating_sub(gap);
        }

        if south.is_some() {
            let south_y = area
                .y
                .saturating_add(area.height)
                .saturating_sub(south_height);
            south_rect = Some(Rect::new(area.x, south_y, area.width, south_height));
            middle_height = south_y.saturating_sub(middle_y);
            if middle_height > 0 {
                let gap = self.vertical_gap(
                    BorderRegion::South,
                    center.is_some() || west.is_some() || east.is_some(),
                    middle_height,
                );
                middle_height = middle_height.saturating_sub(gap);
            }
        }

        let west_width = west
            .map(|item| {
                self.region_extent(
                    BorderRegion::West,
                    item.size_hint.preferred.width,
                    area.width,
                )
            })
            .unwrap_or(0);
        let east_width = east
            .map(|item| {
                self.region_extent(
                    BorderRegion::East,
                    item.size_hint.preferred.width,
                    area.width.saturating_sub(west_width),
                )
            })
            .unwrap_or(0);

        let mut center_x = area.x;
        let mut center_width = area.width;

        if west.is_some() {
            west_rect = Some(Rect::new(area.x, middle_y, west_width, middle_height));
            center_x = center_x.saturating_add(west_width);
            center_width = center_width.saturating_sub(west_width);
            let gap = self.horizontal_gap(BorderRegion::West, center.is_some(), center_width);
            center_x = center_x.saturating_add(gap);
            center_width = center_width.saturating_sub(gap);
        }

        if east.is_some() {
            let east_x = area.x.saturating_add(area.width).saturating_sub(east_width);
            east_rect = Some(Rect::new(east_x, middle_y, east_width, middle_height));
            center_width = east_x.saturating_sub(center_x);
            if center_width > 0 {
                let gap = self.horizontal_gap(BorderRegion::East, center.is_some(), center_width);
                center_width = center_width.saturating_sub(gap);
            }
        }

        if center.is_some() {
            center_rect = Some(Rect::new(center_x, middle_y, center_width, middle_height));
        }

        BorderGeometry {
            north: north_rect,
            south: south_rect,
            west: west_rect,
            east: east_rect,
            center: center_rect,
        }
    }

    pub fn preferred_size(&self, children: &[LayoutItem<Id>]) -> ComponentSize {
        self.aggregate_region_sizes(children, |hint| hint.preferred)
    }

    pub fn content_size_hint(&self, children: &[LayoutItem<Id>]) -> SizeHint {
        SizeHint::new(
            self.aggregate_region_sizes(children, |hint| hint.min),
            self.aggregate_region_sizes(children, |hint| hint.preferred),
            None, // Center fills remaining space — no meaningful upper bound
        )
    }

    fn aggregate_region_sizes(
        &self,
        children: &[LayoutItem<Id>],
        size_of: impl Fn(&SizeHint) -> ComponentSize,
    ) -> ComponentSize {
        let north = region_item(children, &self.placements, BorderRegion::North);
        let south = region_item(children, &self.placements, BorderRegion::South);
        let west = region_item(children, &self.placements, BorderRegion::West);
        let east = region_item(children, &self.placements, BorderRegion::East);
        let center = region_item(children, &self.placements, BorderRegion::Center)
            .or_else(|| first_unplaced(children, &self.placements));

        let middle_width = west
            .map(|item| size_of(&item.size_hint).width)
            .unwrap_or(0)
            .saturating_add(
                center
                    .map(|item| size_of(&item.size_hint).width)
                    .unwrap_or(0),
            )
            .saturating_add(east.map(|item| size_of(&item.size_hint).width).unwrap_or(0))
            .saturating_add(if west.is_some() && center.is_some() {
                self.gap_x
            } else {
                0
            })
            .saturating_add(if east.is_some() && center.is_some() {
                self.gap_x
            } else {
                0
            });
        let width = middle_width
            .max(
                north
                    .map(|item| size_of(&item.size_hint).width)
                    .unwrap_or(0),
            )
            .max(
                south
                    .map(|item| size_of(&item.size_hint).width)
                    .unwrap_or(0),
            );

        let middle_height = west
            .map(|item| size_of(&item.size_hint).height)
            .unwrap_or(0)
            .max(
                center
                    .map(|item| size_of(&item.size_hint).height)
                    .unwrap_or(0),
            )
            .max(
                east.map(|item| size_of(&item.size_hint).height)
                    .unwrap_or(0),
            );
        let mut height = middle_height;
        if let Some(item) = north {
            height = height.saturating_add(size_of(&item.size_hint).height);
            if middle_height > 0 {
                height = height.saturating_add(self.gap_y);
            }
        }
        if let Some(item) = south {
            if middle_height > 0 {
                height = height.saturating_add(self.gap_y);
            }
            height = height.saturating_add(size_of(&item.size_hint).height);
        }

        ComponentSize::new(width, height)
    }

    fn region_extent(&self, region: BorderRegion, preferred: u16, available: u16) -> u16 {
        self.region_sizes
            .get(&region)
            .copied()
            .unwrap_or(preferred)
            .min(available)
    }

    fn clamp_resized_extent(&self, region: BorderRegion, extent: u16, available: u16) -> u16 {
        let Some(config) = self.resize_configs.get(&region).copied() else {
            return extent.min(available);
        };
        let max = config.max.unwrap_or(available).min(available);
        extent.clamp(config.min.min(max), max)
    }

    fn horizontal_gap(&self, region: BorderRegion, has_pair: bool, available: u16) -> u16 {
        if !has_pair || available == 0 {
            return 0;
        }
        let _ = region;
        self.gap_x.min(available)
    }

    fn vertical_gap(&self, region: BorderRegion, has_pair: bool, available: u16) -> u16 {
        if !has_pair || available == 0 {
            return 0;
        }
        let _ = region;
        self.gap_y.min(available)
    }

    fn hit_resize_region(
        &self,
        geometry: BorderGeometry,
        area: Rect,
        column: u16,
        row: u16,
    ) -> Option<BorderRegion> {
        if let Some(west) = geometry.west
            && geometry.center.is_some()
            && self.resize_configs.contains_key(&BorderRegion::West)
        {
            let west_x = west.x.saturating_add(west.width.saturating_sub(1));
            if splitter_hit_vertical(
                column,
                row,
                west_x,
                Rect::new(area.x, west.y, area.width, west.height),
            ) {
                return Some(BorderRegion::West);
            }
            if let Some(center) = geometry.center
                && splitter_hit_vertical(
                    column,
                    row,
                    center.x,
                    Rect::new(area.x, center.y, area.width, center.height),
                )
            {
                return Some(BorderRegion::West);
            }
        }

        if let Some(east) = geometry.east
            && geometry.center.is_some()
            && self.resize_configs.contains_key(&BorderRegion::East)
        {
            if splitter_hit_vertical(
                column,
                row,
                east.x,
                Rect::new(area.x, east.y, area.width, east.height),
            ) {
                return Some(BorderRegion::East);
            }
            if let Some(center) = geometry.center {
                let center_right = center.x.saturating_add(center.width.saturating_sub(1));
                if splitter_hit_vertical(
                    column,
                    row,
                    center_right,
                    Rect::new(area.x, center.y, area.width, center.height),
                ) {
                    return Some(BorderRegion::East);
                }
            }
        }

        if let Some(north) = geometry.north
            && geometry.center.is_some()
            && self.resize_configs.contains_key(&BorderRegion::North)
        {
            let north_y = north.y.saturating_add(north.height.saturating_sub(1));
            if splitter_hit_horizontal(
                column,
                row,
                north_y,
                Rect::new(north.x, area.y, north.width, area.height),
            ) {
                return Some(BorderRegion::North);
            }
            if let Some(center) = geometry.center
                && splitter_hit_horizontal(
                    column,
                    row,
                    center.y,
                    Rect::new(center.x, area.y, center.width, area.height),
                )
            {
                return Some(BorderRegion::North);
            }
        }

        if let Some(south) = geometry.south
            && geometry.center.is_some()
            && self.resize_configs.contains_key(&BorderRegion::South)
        {
            if splitter_hit_horizontal(
                column,
                row,
                south.y,
                Rect::new(south.x, area.y, south.width, area.height),
            ) {
                return Some(BorderRegion::South);
            }
            if let Some(center) = geometry.center {
                let center_bottom = center.y.saturating_add(center.height.saturating_sub(1));
                if splitter_hit_horizontal(
                    column,
                    row,
                    center_bottom,
                    Rect::new(center.x, area.y, center.width, area.height),
                ) {
                    return Some(BorderRegion::South);
                }
            }
        }

        None
    }
}

impl<Id: Clone + Eq + Hash + 'static> Layout<Id> for BorderLayout<Id> {
    fn add_child(&mut self, id: &Id) {
        Self::add_child(self, id);
    }

    fn remove_child(&mut self, id: &Id) {
        Self::remove_child(self, id);
    }

    fn replace_child(&mut self, old_id: &Id, new_id: &Id) {
        Self::replace_child(self, old_id, new_id);
    }

    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)>
    where
        Id: Clone,
    {
        Self::child_areas(self, area, children)
    }

    fn content_size_hint(&self, children: &[LayoutItem<Id>]) -> SizeHint {
        Self::content_size_hint(self, children)
    }

    fn mouse_down(
        &mut self,
        area: Rect,
        children: &[LayoutItem<Id>],
        column: u16,
        row: u16,
    ) -> bool {
        let geometry = self.geometry(area, children);
        self.active_resize = self.hit_resize_region(geometry, area, column, row);
        self.hover_resize = self.active_resize;
        self.active_resize.is_some()
    }

    fn mouse_drag(
        &mut self,
        area: Rect,
        _children: &[LayoutItem<Id>],
        column: u16,
        row: u16,
    ) -> bool {
        let Some(region) = self.active_resize else {
            return false;
        };
        let extent = match region {
            BorderRegion::West => column.saturating_sub(area.x),
            BorderRegion::East => area.x.saturating_add(area.width).saturating_sub(column),
            BorderRegion::North => row.saturating_sub(area.y),
            BorderRegion::South => area.y.saturating_add(area.height).saturating_sub(row),
            BorderRegion::Center => 0,
        };
        let available = match region {
            BorderRegion::West | BorderRegion::East => area.width,
            BorderRegion::North | BorderRegion::South => area.height,
            BorderRegion::Center => 0,
        };
        self.region_sizes
            .insert(region, self.clamp_resized_extent(region, extent, available));
        self.hover_resize = Some(region);
        true
    }

    fn mouse_move(
        &mut self,
        area: Rect,
        children: &[LayoutItem<Id>],
        column: u16,
        row: u16,
    ) -> bool {
        if self.active_resize.is_some() {
            return true;
        }
        self.hover_resize =
            self.hit_resize_region(self.geometry(area, children), area, column, row);
        self.hover_resize.is_some()
    }

    fn mouse_up(
        &mut self,
        _area: Rect,
        _children: &[LayoutItem<Id>],
        _column: u16,
        _row: u16,
    ) -> bool {
        let was_active = self.active_resize.is_some();
        self.active_resize = None;
        self.hover_resize = None;
        was_active
    }

    fn render_overlay(
        &self,
        area: Rect,
        children: &[LayoutItem<Id>],
        _widgets: &[&dyn WidgetNode<Id>],
        buf: &mut Buffer,
        theme: &Theme,
    ) {
        let geometry = self.geometry(area, children);
        let active_style = Style::default().fg(theme.fgbg_or_default(THEME_BORDER_RESIZE).fg);
        let normal_style = Style::default().fg(theme.fgbg_or_default(THEME_BORDER).fg);

        if let Some(west) = geometry.west
            && geometry.center.is_some()
            && self.resize_configs.contains_key(&BorderRegion::West)
        {
            let style = if self.hover_resize == Some(BorderRegion::West)
                || self.active_resize == Some(BorderRegion::West)
            {
                active_style
            } else {
                normal_style
            };
            let west_x = west.x.saturating_add(west.width.saturating_sub(1));
            for y in west.y..west.y.saturating_add(west.height) {
                buf[(west_x, y)].set_style(style);
            }
            if let Some(center) = geometry.center {
                for y in center.y..center.y.saturating_add(center.height) {
                    buf[(center.x, y)].set_style(style);
                }
            }
        }
        if let Some(east) = geometry.east
            && geometry.center.is_some()
            && self.resize_configs.contains_key(&BorderRegion::East)
        {
            let style = if self.hover_resize == Some(BorderRegion::East)
                || self.active_resize == Some(BorderRegion::East)
            {
                active_style
            } else {
                normal_style
            };
            for y in east.y..east.y.saturating_add(east.height) {
                buf[(east.x, y)].set_style(style);
            }
            if let Some(center) = geometry.center {
                let center_right = center.x.saturating_add(center.width.saturating_sub(1));
                for y in center.y..center.y.saturating_add(center.height) {
                    buf[(center_right, y)].set_style(style);
                }
            }
        }
        if let Some(north) = geometry.north
            && geometry.center.is_some()
            && self.resize_configs.contains_key(&BorderRegion::North)
        {
            let style = if self.hover_resize == Some(BorderRegion::North)
                || self.active_resize == Some(BorderRegion::North)
            {
                active_style
            } else {
                normal_style
            };
            let north_y = north.y.saturating_add(north.height.saturating_sub(1));
            for x in north.x..north.x.saturating_add(north.width) {
                buf[(x, north_y)].set_style(style);
            }
            if let Some(center) = geometry.center {
                for x in center.x..center.x.saturating_add(center.width) {
                    buf[(x, center.y)].set_style(style);
                }
            }
        }
        if let Some(south) = geometry.south
            && geometry.center.is_some()
            && self.resize_configs.contains_key(&BorderRegion::South)
        {
            let style = if self.hover_resize == Some(BorderRegion::South)
                || self.active_resize == Some(BorderRegion::South)
            {
                active_style
            } else {
                normal_style
            };
            for x in south.x..south.x.saturating_add(south.width) {
                buf[(x, south.y)].set_style(style);
            }
            if let Some(center) = geometry.center {
                let center_bottom = center.y.saturating_add(center.height.saturating_sub(1));
                for x in center.x..center.x.saturating_add(center.width) {
                    buf[(x, center_bottom)].set_style(style);
                }
            }
        }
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

fn next_auto_region<Id>(
    placements: &[(Id, BorderRegion)],
    auto_regions: &[BorderRegion],
) -> Option<BorderRegion> {
    auto_regions
        .iter()
        .copied()
        .find(|candidate| !placements.iter().any(|(_, region)| region == candidate))
}

fn region_item<'a, Id: Clone + Eq + Hash>(
    children: &'a [LayoutItem<Id>],
    placements: &[(Id, BorderRegion)],
    region: BorderRegion,
) -> Option<&'a LayoutItem<Id>> {
    let id = placements
        .iter()
        .find(|(_, placed_region)| *placed_region == region)
        .map(|(id, _)| id)?;
    children.iter().find(|item| &item.id == id)
}

fn first_unplaced<'a, Id: Clone + Eq + Hash>(
    children: &'a [LayoutItem<Id>],
    placements: &[(Id, BorderRegion)],
) -> Option<&'a LayoutItem<Id>> {
    children
        .iter()
        .find(|item| !placements.iter().any(|(id, _)| id == &item.id))
}
