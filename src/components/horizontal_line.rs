use std::hash::Hash;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};

use crate::components::border::{
    BorderPreset, BorderPropagation, BorderStyle, BorderType, ControlChrome,
};
use crate::components::padding::{Padding, inset_rect};
use crate::layouts::{FlexCross, FlexLayout, Layout, LayoutItem};
use crate::text::screen_width;
use crate::themes::{THEME_NORMAL, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeConstraint, ThemeBinding, Themed, UiAction, UiRawEvent, WidgetNode,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HorizontalLineStyle {
    Single,
    Double,
    Thick,
    UpperHalfBlock,
    LowerHalfBlock,
}

impl HorizontalLineStyle {
    fn glyph(self) -> char {
        match self {
            Self::Single => '\u{2500}',
            Self::Double => '\u{2550}',
            Self::Thick => '\u{2501}',
            Self::UpperHalfBlock => '\u{2580}',
            Self::LowerHalfBlock => '\u{2584}',
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HorizontalLineVerticalAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HorizontalLineRegion {
    Start,
    Center,
    End,
}

struct HorizontalLineChild<Id: Clone + Eq + Hash + 'static> {
    region: HorizontalLineRegion,
    widget: Box<dyn WidgetNode<Id>>,
}

pub struct HorizontalLine<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    title: Option<String>,
    line_char: char,
    line_vertical_align: HorizontalLineVerticalAlign,
    chrome: ControlChrome<Id>,
    padding: Padding,
    size_constraint: SizeConstraint,
    theme_binding: ThemeBinding,
    children: Vec<HorizontalLineChild<Id>>,
    active_child: Option<usize>,
    focused: bool,
}

impl<Id: Clone + Eq + Hash + 'static> HorizontalLine<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            title: None,
            line_char: HorizontalLineStyle::Single.glyph(),
            line_vertical_align: HorizontalLineVerticalAlign::Center,
            chrome: ControlChrome::from_style(BorderStyle::from_preset(BorderPreset::None))
                .with_theme_prefix("system.line.border"),
            padding: Padding::default(),
            size_constraint: SizeConstraint::default(),
            theme_binding: ThemeBinding::default(),
            children: Vec::new(),
            active_child: None,
            focused: false,
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn with_line_style(mut self, style: HorizontalLineStyle) -> Self {
        self.line_char = style.glyph();
        self
    }

    pub fn with_line_char(mut self, line_char: char) -> Self {
        self.line_char = line_char;
        self
    }

    pub fn with_line_vertical_align(
        mut self,
        line_vertical_align: HorizontalLineVerticalAlign,
    ) -> Self {
        self.line_vertical_align = line_vertical_align;
        self
    }

    pub fn with_no_border(self) -> Self {
        self.with_border_type(BorderType::None, BorderPropagation::Local)
    }

    pub fn with_border_type(
        mut self,
        border_type: BorderType,
        propagation: BorderPropagation,
    ) -> Self {
        if !matches!(propagation, BorderPropagation::OnlyInherited) {
            self.chrome.set_border_type(border_type);
        }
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

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.padding = padding;
        self
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme);
        self
    }

    pub fn add_start<W: WidgetNode<Id> + 'static>(mut self, child: W) -> Self {
        self.children.push(HorizontalLineChild {
            region: HorizontalLineRegion::Start,
            widget: Box::new(child),
        });
        self
    }

    pub fn add_center<W: WidgetNode<Id> + 'static>(mut self, child: W) -> Self {
        self.children.push(HorizontalLineChild {
            region: HorizontalLineRegion::Center,
            widget: Box::new(child),
        });
        self
    }

    pub fn add_end<W: WidgetNode<Id> + 'static>(mut self, child: W) -> Self {
        self.children.push(HorizontalLineChild {
            region: HorizontalLineRegion::End,
            widget: Box::new(child),
        });
        self
    }

    fn draw_legacy_line(&self, buf: &mut Buffer, area: Rect, theme: &Theme) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let line_style = Style::default().fg(Color::White).bg(normal.bg);
        let text_style = Style::default().fg(normal.fg).bg(normal.bg);

        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(" ");
                cell.set_style(text_style);
            }
        }

        let mut x = area.x;
        if let Some(title) = &self.title {
            let available = area.width as usize;
            if available == 0 {
                return;
            }
            buf.set_stringn(x, area.y, title, available, text_style);
            let consumed = screen_width(title).min(available) as u16;
            x = x.saturating_add(consumed);
            if x < area.x.saturating_add(area.width) {
                if let Some(cell) = buf.cell_mut((x, area.y)) {
                    cell.set_symbol(" ");
                    cell.set_style(text_style);
                }
                x = x.saturating_add(1);
            }
        }

        let line = self.line_char.to_string();
        while x < area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(&line);
                cell.set_style(line_style);
            }
            x = x.saturating_add(1);
        }
    }

    fn draw_line_fill(&self, buf: &mut Buffer, area: Rect, theme: &Theme) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let line_style = Style::default().fg(Color::White).bg(normal.bg);
        let line = self.line_char.to_string();
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(&line);
                cell.set_style(line_style);
            }
        }
    }

    fn fill_background(&self, buf: &mut Buffer, area: Rect, theme: &Theme) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let style = Style::default().bg(normal.bg).fg(normal.fg);
        for y in area.y..area.y.saturating_add(area.height) {
            for x in area.x..area.x.saturating_add(area.width) {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_symbol(" ");
                    cell.set_style(style);
                }
            }
        }
    }

    fn child_items(&self, region: HorizontalLineRegion) -> Vec<(usize, LayoutItem<Id>)> {
        self.children
            .iter()
            .enumerate()
            .filter(|(_, child)| child.region == region)
            .map(|(index, child)| {
                (
                    index,
                    LayoutItem {
                        id: child.widget.widget_id().clone(),
                        size_hint: child.widget.size_hint(),
                    },
                )
            })
            .collect()
    }

    fn region_layout(region: HorizontalLineRegion) -> FlexLayout {
        match region {
            HorizontalLineRegion::Start => FlexLayout::horizontal_start()
                .with_gap(1)
                .with_cross(FlexCross::Center),
            HorizontalLineRegion::Center => FlexLayout::horizontal_center()
                .with_gap(1)
                .with_cross(FlexCross::Center),
            HorizontalLineRegion::End => FlexLayout::horizontal_end()
                .with_gap(1)
                .with_cross(FlexCross::Center),
        }
    }

    fn child_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        if area.width == 0 || area.height == 0 || self.children.is_empty() {
            return Vec::new();
        }

        let start_items = self.child_items(HorizontalLineRegion::Start);
        let center_items = self.child_items(HorizontalLineRegion::Center);
        let end_items = self.child_items(HorizontalLineRegion::End);
        let start_layout_items: Vec<LayoutItem<Id>> =
            start_items.iter().map(|(_, item)| item.clone()).collect();
        let end_layout_items: Vec<LayoutItem<Id>> =
            end_items.iter().map(|(_, item)| item.clone()).collect();

        let start_layout = Self::region_layout(HorizontalLineRegion::Start);
        let center_layout = Self::region_layout(HorizontalLineRegion::Center);
        let end_layout = Self::region_layout(HorizontalLineRegion::End);

        let start_width = start_layout
            .content_size_hint(&start_layout_items)
            .preferred
            .width
            .min(area.width);
        let remaining_after_start = area.width.saturating_sub(start_width);
        let end_width = end_layout
            .content_size_hint(&end_layout_items)
            .preferred
            .width
            .min(remaining_after_start);
        let center_width = area
            .width
            .saturating_sub(start_width)
            .saturating_sub(end_width);

        let start_area = Rect::new(area.x, area.y, start_width, area.height);
        let center_area = Rect::new(
            area.x.saturating_add(start_width),
            area.y,
            center_width,
            area.height,
        );
        let end_area = Rect::new(
            area.x.saturating_add(area.width).saturating_sub(end_width),
            area.y,
            end_width,
            area.height,
        );

        let mut areas = Vec::new();
        for region in [
            HorizontalLineRegion::Start,
            HorizontalLineRegion::Center,
            HorizontalLineRegion::End,
        ] {
            let (layout, region_area, region_items) = match region {
                HorizontalLineRegion::Start => (start_layout, start_area, &start_items),
                HorizontalLineRegion::Center => (center_layout, center_area, &center_items),
                HorizontalLineRegion::End => (end_layout, end_area, &end_items),
            };
            let layout_items: Vec<LayoutItem<Id>> =
                region_items.iter().map(|(_, item)| item.clone()).collect();
            for (child_id, child_area) in layout.child_areas(region_area, &layout_items) {
                if let Some((index, _)) = region_items.iter().find(|(_, item)| item.id == child_id)
                {
                    areas.push((*index, child_area));
                }
            }
        }
        areas
    }

    fn first_focusable_child_index(&self) -> Option<usize> {
        self.children
            .iter()
            .enumerate()
            .find(|(_, child)| child.widget.can_focus())
            .map(|(index, _)| index)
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
            .rev()
            .find(|(_, child)| child.widget.can_focus())
            .map(|(index, _)| index)
    }

    fn sync_child_focus(&mut self) {
        if self.focused {
            self.active_child = self
                .active_child
                .filter(|index| {
                    self.children
                        .get(*index)
                        .is_some_and(|child| child.widget.can_focus())
                })
                .or_else(|| self.first_focusable_child_index());
        } else {
            self.active_child = None;
        }

        for (index, child) in self.children.iter_mut().enumerate() {
            child
                .widget
                .set_focused(self.focused && self.active_child == Some(index));
        }
    }

    fn child_area(&self, area: Rect, index: usize) -> Option<Rect> {
        self.child_areas(area)
            .into_iter()
            .find(|(child_index, _)| *child_index == index)
            .map(|(_, rect)| rect)
    }

    fn route_pointer_event(
        &mut self,
        area: Rect,
        event: UiRawEvent,
        column: u16,
        row: u16,
        bus: &mut crate::system::EventBus,
    ) -> EventResult {
        let child_areas = self.child_areas(area);

        if let Some(active_index) = self.active_child
            && let Some((_, active_area)) = child_areas
                .iter()
                .copied()
                .find(|(child_index, _)| *child_index == active_index)
        {
            if self.children[active_index].widget.can_focus() {
                self.active_child = Some(active_index);
                self.sync_child_focus();
            }
            let result = self.children[active_index]
                .widget
                .handle_event(active_area, event, bus);
            if result.is_consumed() {
                return result;
            }
        }

        for (index, child_area) in child_areas.into_iter().rev() {
            if Some(index) == self.active_child {
                continue;
            }
            if !self.children[index]
                .widget
                .handles_pointer(child_area, column, row)
            {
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

    fn content_preferred_height(&self) -> u16 {
        if self.children.is_empty() {
            1
        } else {
            self.children
                .iter()
                .map(|child| child.widget.size_hint().preferred.height.max(1))
                .max()
                .unwrap_or(1)
        }
    }

    fn line_y(&self, area: Rect) -> u16 {
        match self.line_vertical_align {
            HorizontalLineVerticalAlign::Top => area.y,
            HorizontalLineVerticalAlign::Center => {
                area.y.saturating_add(area.height.saturating_sub(1) / 2)
            }
            HorizontalLineVerticalAlign::Bottom => {
                area.y.saturating_add(area.height.saturating_sub(1))
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for HorizontalLine<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for HorizontalLine<Id> {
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
        self.active_child = self
            .children
            .iter()
            .enumerate()
            .rev()
            .find(|(_, child)| child.widget.can_focus())
            .map(|(index, _)| index);
        self.sync_child_focus();
        if let Some(index) = self.active_child {
            self.children[index].widget.focus_last();
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for HorizontalLine<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.theme_binding.set_merged_theme(theme.clone());
        }
        for child in &mut self.children {
            child.widget.apply_theme(theme.clone());
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> HandleEvent for HorizontalLine<Id> {
    fn handles_pointer(&self, area: Rect, column: u16, row: u16) -> bool {
        if column >= area.x
            && column < area.x.saturating_add(area.width)
            && row >= area.y
            && row < area.y.saturating_add(area.height)
        {
            return true;
        }

        self.child_areas(area)
            .into_iter()
            .any(|(index, child_area)| {
                self.children[index]
                    .widget
                    .handles_pointer(child_area, column, row)
            })
    }

    fn handle_event(
        &mut self,
        area: Rect,
        event: UiRawEvent,
        bus: &mut crate::system::EventBus,
    ) -> EventResult {
        if self.children.is_empty() {
            return EventResult::Bubble;
        }

        match event {
            UiRawEvent::MouseDown { column, row }
            | UiRawEvent::MouseMove { column, row }
            | UiRawEvent::MouseDownRight { column, row }
            | UiRawEvent::MouseDrag { column, row }
            | UiRawEvent::MouseUp { column, row }
            | UiRawEvent::ScrollUp { column, row }
            | UiRawEvent::ScrollDown { column, row }
            | UiRawEvent::ScrollLeft { column, row }
            | UiRawEvent::ScrollRight { column, row } => {
                self.route_pointer_event(area, event, column, row, bus)
            }
            UiRawEvent::MoveDown => {
                if let Some(next) = self
                    .active_child
                    .and_then(|index| self.next_focusable_child_index(index))
                {
                    self.active_child = Some(next);
                    self.sync_child_focus();
                    self.children[next].widget.focus_first();
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MoveUp => {
                if let Some(prev) = self
                    .active_child
                    .and_then(|index| self.prev_focusable_child_index(index))
                {
                    self.active_child = Some(prev);
                    self.sync_child_focus();
                    self.children[prev].widget.focus_last();
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            _ => {
                let Some(index) = self.active_child else {
                    return EventResult::Bubble;
                };
                let Some(child_area) = self.child_area(area, index) else {
                    return EventResult::Bubble;
                };
                self.children[index]
                    .widget
                    .handle_event(child_area, event, bus)
            }
        }
    }

    fn handle_hotkey(
        &mut self,
        key: crossterm::event::KeyEvent,
        bus: &mut crate::system::EventBus,
    ) -> EventResult {
        for child in &mut self.children {
            let result = child.widget.handle_hotkey(key, bus);
            if result.is_consumed() {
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

impl<Id: Clone + Eq + Hash + 'static> Render for HorizontalLine<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let theme = self.theme_binding.resolve(&ctx.theme);
        let outer = inset_rect(area, self.padding.margin);
        if outer.width == 0 || outer.height == 0 {
            return;
        }
        let border = self.chrome.resolved_visual(&theme, false, false);
        let Some(inner) = border.render(frame, outer) else {
            return;
        };
        let inner = inset_rect(inner, self.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        let line_area = Rect::new(inner.x, self.line_y(inner), inner.width, 1);
        if self.children.is_empty() {
            self.fill_background(frame.buffer_mut(), inner, &theme);
            self.draw_legacy_line(frame.buffer_mut(), line_area, &theme);
            return;
        }

        self.fill_background(frame.buffer_mut(), inner, &theme);
        self.draw_line_fill(frame.buffer_mut(), line_area, &theme);
        let mut deferred_active: Option<(usize, Rect)> = None;
        for (index, child_area) in self.child_areas(inner) {
            if self.active_child == Some(index) {
                deferred_active = Some((index, child_area));
                continue;
            }
            self.children[index]
                .widget
                .render_with_context(frame, child_area, ctx);
        }
        if let Some((index, child_area)) = deferred_active {
            self.children[index]
                .widget
                .render_with_context(frame, child_area, ctx);
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for HorizontalLine<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        let border = self.chrome.visual();
        let content_width = if self.children.is_empty() {
            self.title
                .as_ref()
                .map(|title| screen_width(title).min(u16::MAX as usize) as u16 + 2)
                .unwrap_or(1)
        } else {
            let start = Self::region_layout(HorizontalLineRegion::Start)
                .content_size_hint(
                    &self
                        .child_items(HorizontalLineRegion::Start)
                        .into_iter()
                        .map(|(_, item)| item)
                        .collect::<Vec<_>>(),
                )
                .preferred
                .width;
            let center = Self::region_layout(HorizontalLineRegion::Center)
                .content_size_hint(
                    &self
                        .child_items(HorizontalLineRegion::Center)
                        .into_iter()
                        .map(|(_, item)| item)
                        .collect::<Vec<_>>(),
                )
                .preferred
                .width;
            let end = Self::region_layout(HorizontalLineRegion::End)
                .content_size_hint(
                    &self
                        .child_items(HorizontalLineRegion::End)
                        .into_iter()
                        .map(|(_, item)| item)
                        .collect::<Vec<_>>(),
                )
                .preferred
                .width;
            start.saturating_add(center).saturating_add(end).max(1)
        };
        let preferred = self.size_constraint.apply_to(ComponentSize::new(
            content_width
                .saturating_add(self.padding.width_overhead())
                .saturating_add(border.width_overhead()),
            self.content_preferred_height()
                .saturating_add(self.padding.height_overhead())
                .saturating_add(border.height_overhead()),
        ));
        let min = ComponentSize::new(1, preferred.height.max(1));
        let max = match (self.size_constraint.width, self.size_constraint.height) {
            (None, None) => None,
            (Some(width), None) => Some(ComponentSize::new(width, u16::MAX)),
            (None, Some(height)) => Some(ComponentSize::new(u16::MAX, height)),
            (Some(width), Some(height)) => Some(ComponentSize::new(width, height)),
        };
        crate::traits::SizeHint::new(min, preferred, max)
    }
}
