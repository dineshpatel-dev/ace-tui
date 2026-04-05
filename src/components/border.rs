use std::hash::Hash;

use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::symbols::border;
use ratatui::Frame;
use ratatui::widgets::Paragraph;
use ratatui::widgets::{Block, BorderType as RatatuiBorderType, Borders, Widget as RatatuiWidget};

use crate::layouts::{BorderRowLayout, Layout, LayoutItem};
use crate::text::screen_width;
use crate::themes::{Theme, THEME_BORDER_TYPE};
use crate::traits::{ComponentContext, ComponentSize, HorizontalGradient, SizeHint, Widget, WidgetNode};
use crate::themes::{
    ThemeValue, THEME_DATAENTRY_BACKGROUND,
    THEME_NORMAL, THEME_PANE_TITLE, THEME_PANE_TITLEBAR, THEME_PANE_TITLEBAR_FOCUS,
    THEME_PANE_TITLEBAR_GRADIENT_END, THEME_PANE_TITLEBAR_GRADIENT_START,
    THEME_PANE_TITLEBAR_FOCUS_GRADIENT_END, THEME_PANE_TITLEBAR_FOCUS_GRADIENT_START,
    THEME_PANE_TITLE_FOCUS,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BorderType {
    None,
    Inset,
    Square,
    Plain,
    #[default]
    Rounded,
    Double,
}

impl BorderType {
    pub const fn has_border(self) -> bool {
        !matches!(self, Self::None | Self::Inset)
    }

    pub const fn ratatui_type(self) -> RatatuiBorderType {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain => RatatuiBorderType::Plain,
            Self::Rounded => RatatuiBorderType::Rounded,
            Self::Double => RatatuiBorderType::Double,
        }
    }

    pub const fn attached_dropdown_set(self) -> border::Set<'static> {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain => border::Set {
                top_left: "\u{251C}",
                top_right: "\u{2524}",
                ..border::PLAIN
            },
            Self::Rounded => border::Set {
                top_left: "\u{251C}",
                top_right: "\u{2524}",
                ..border::ROUNDED
            },
            Self::Double => border::Set {
                top_left: "\u{2560}",
                top_right: "\u{2563}",
                ..border::DOUBLE
            },
        }
    }

    pub const fn bottom_right_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain => "\u{2518}",
            Self::Rounded => "\u{256F}",
            Self::Double => "\u{255D}",
        }
    }

    pub const fn top_left_corner_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain => "\u{250C}",
            Self::Rounded => "\u{256D}",
            Self::Double => "\u{2554}",
        }
    }

    pub const fn top_right_corner_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain => "\u{2510}",
            Self::Rounded => "\u{256E}",
            Self::Double => "\u{2557}",
        }
    }

    pub const fn bottom_left_corner_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain => "\u{2514}",
            Self::Rounded => "\u{2570}",
            Self::Double => "\u{255A}",
        }
    }

    pub const fn vertical_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain | Self::Rounded => "\u{2502}",
            Self::Double => "\u{2551}",
        }
    }

    pub const fn horizontal_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain | Self::Rounded => "\u{2500}",
            Self::Double => "\u{2550}",
        }
    }

    pub const fn vertical_top_join_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain | Self::Rounded => "\u{252C}",
            Self::Double => "\u{2566}",
        }
    }

    pub const fn vertical_bottom_join_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain | Self::Rounded => "\u{2534}",
            Self::Double => "\u{2569}",
        }
    }

    pub const fn horizontal_left_join_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain | Self::Rounded => "\u{251C}",
            Self::Double => "\u{2560}",
        }
    }

    pub const fn horizontal_right_join_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain | Self::Rounded => "\u{2524}",
            Self::Double => "\u{2563}",
        }
    }

    pub const fn cross_symbol(self) -> &'static str {
        match self {
            Self::None | Self::Inset | Self::Square | Self::Plain | Self::Rounded => "\u{253C}",
            Self::Double => "\u{256C}",
        }
    }

    pub fn from_theme_value(value: &str) -> Self {
        match value.to_ascii_lowercase().as_str() {
            "none" => Self::None,
            "inset" => Self::Inset,
            "square" => Self::Square,
            "single" => Self::Plain,
            "plain" => Self::Plain,
            "double" => Self::Double,
            _ => Self::Rounded,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BorderPreset {
    None,
    Inset,
    Square,
    Rounded,
    Double,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BorderPropagation {
    #[default]
    Local,
    Branch,
    OnlyInherited,
}

#[derive(Clone, Debug)]
pub struct BorderStyle {
    title: String,
    style: Style,
    border_type: BorderType,
    border_type_override: bool,
    inset_fg_gradient: Option<(Color, Color)>,
    inset_bg_gradient: Option<(Color, Color)>,
    inset_focus_fg_gradient: Option<(Color, Color)>,
    inset_focus_bg_gradient: Option<(Color, Color)>,
}

impl BorderStyle {
    pub fn new() -> Self {
        Self {
            title: String::new(),
            style: Style::default(),
            border_type: BorderType::None,
            border_type_override: false,
            inset_fg_gradient: None,
            inset_bg_gradient: None,
            inset_focus_fg_gradient: None,
            inset_focus_bg_gradient: None,
        }
    }

    pub fn from_preset(preset: BorderPreset) -> Self {
        match preset {
            BorderPreset::None => Self::new(),
            BorderPreset::Inset => Self::new().with_border_type(BorderType::Inset),
            BorderPreset::Square => Self::new().with_border_type(BorderType::Square),
            BorderPreset::Rounded => Self::new().with_border_type(BorderType::Rounded),
            BorderPreset::Double => Self::new().with_border_type(BorderType::Double),
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    pub fn with_border_type(mut self, border_type: BorderType) -> Self {
        self.border_type = border_type;
        self.border_type_override = true;
        self
    }

    pub fn with_inset_fg_gradient(mut self, start: Color, end: Color) -> Self {
        self.inset_fg_gradient = Some((start, end));
        self
    }

    pub fn with_inset_bg_gradient(mut self, start: Color, end: Color) -> Self {
        self.inset_bg_gradient = Some((start, end));
        self
    }

    pub fn with_inset_focus_fg_gradient(mut self, start: Color, end: Color) -> Self {
        self.inset_focus_fg_gradient = Some((start, end));
        self
    }

    pub fn with_inset_focus_bg_gradient(mut self, start: Color, end: Color) -> Self {
        self.inset_focus_bg_gradient = Some((start, end));
        self
    }

    pub fn has_border(&self) -> bool {
        self.border_type.has_border()
    }

    pub fn is_shown(&self) -> bool {
        self.has_border()
    }

    /// Extra width consumed by the border (left + right walls).
    pub fn width_overhead(&self) -> u16 {
        if self.has_border() { 2 } else { 0 }
    }

    /// Extra height consumed by the border (top + bottom walls).
    pub fn height_overhead(&self) -> u16 {
        if self.has_border() { 2 } else { 0 }
    }

    pub fn style(&self) -> Style {
        self.style
    }

    pub fn inset_fg_gradient(&self) -> Option<(Color, Color)> {
        self.inset_fg_gradient
    }

    pub fn inset_bg_gradient(&self) -> Option<(Color, Color)> {
        self.inset_bg_gradient
    }

    pub fn inset_focus_fg_gradient(&self) -> Option<(Color, Color)> {
        self.inset_focus_fg_gradient
    }

    pub fn inset_focus_bg_gradient(&self) -> Option<(Color, Color)> {
        self.inset_focus_bg_gradient
    }

    pub fn border_type(&self) -> BorderType {
        self.border_type
    }

    pub fn kind(&self) -> BorderType {
        self.border_type()
    }

    pub fn with_theme(mut self, theme: &Theme) -> Self {
        self = self.with_theme_keys(theme, &[THEME_BORDER_TYPE]);
        self
    }

    pub fn with_theme_keys(mut self, theme: &Theme, keys: &[&str]) -> Self {
        if !self.border_type_override {
            self.border_type = BorderType::from_theme_value(
                &theme.text_from_keys_or_default(keys, "rounded"),
            );
        }
        self
    }

    pub fn render(&self, frame: &mut Frame<'_>, area: Rect) -> Option<Rect> {
        self.render_buffer(frame.buffer_mut(), area)
    }

    pub fn content_area(&self, area: Rect) -> Option<Rect> {
        if area.width == 0 || area.height == 0 {
            return None;
        }
        if !self.has_border() {
            return Some(area);
        }
        if area.width < 2 || area.height < 2 {
            return None;
        }
        Some(Rect::new(
            area.x.saturating_add(1),
            area.y.saturating_add(1),
            area.width.saturating_sub(2),
            area.height.saturating_sub(2),
        ))
    }

    pub fn content_area_with_title(&self, area: Rect, has_title: bool) -> Option<Rect> {
        if self.has_border() {
            return self.content_area(area);
        }
        if !has_title {
            return self.content_area(area);
        }
        if area.width == 0 || area.height <= 1 {
            return None;
        }
        Some(Rect::new(
            area.x,
            area.y.saturating_add(1),
            area.width,
            area.height.saturating_sub(1),
        ))
    }

    pub fn render_buffer(&self, buf: &mut Buffer, area: Rect) -> Option<Rect> {
        let inner = self.content_area(area)?;

        let block = Block::default()
            .borders(Borders::ALL)
            .title(self.title.clone())
            .border_style(self.style)
            .border_type(self.border_type.ratatui_type());
        if self.has_border() {
            block.render(area, buf);
        }
        Some(inner)
    }
}

struct BorderChild<Id: Clone + Eq + Hash> {
    widget: Box<dyn WidgetNode<Id>>,
}

pub struct ComponentBorder<Id: Clone + Eq + Hash + 'static> {
    visual: BorderStyle,
    title: Option<String>,
    top_band: BorderBand<Id>,
    bottom_band: BorderBand<Id>,
}

#[derive(Clone, Debug)]
pub struct ControlChrome<Id: Clone + Eq + Hash + 'static> {
    border: ComponentBorder<Id>,
    focused_border_style: Option<Style>,
    hovered_border_style: Option<Style>,
    theme_key_prefix: Option<String>,
}

impl<Id: Clone + Eq + Hash + 'static> Clone for ComponentBorder<Id> {
    fn clone(&self) -> Self {
        Self {
            visual: self.visual.clone(),
            title: self.title.clone(),
            // Border-band children are only used by container-style components.
            // Leaf component clones only need the shared visual/title border state.
            top_band: BorderBand::new_top(),
            bottom_band: BorderBand::new_bottom(),
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> ControlChrome<Id> {
    pub fn new() -> Self {
        Self {
            border: ComponentBorder::new(),
            focused_border_style: None,
            hovered_border_style: None,
            theme_key_prefix: None,
        }
    }

    pub fn from_border(border: ComponentBorder<Id>) -> Self {
        Self {
            border,
            ..Self::new()
        }
    }

    pub fn from_style(style: BorderStyle) -> Self {
        Self::from_border(ComponentBorder::from_style(style))
    }

    pub fn border(&self) -> &ComponentBorder<Id> {
        &self.border
    }

    pub fn border_mut(&mut self) -> &mut ComponentBorder<Id> {
        &mut self.border
    }

    pub fn set_border(&mut self, border: ComponentBorder<Id>) {
        self.border = border;
    }

    pub fn visual(&self) -> &BorderStyle {
        self.border.visual()
    }

    pub fn set_visual(&mut self, visual: BorderStyle) {
        self.border.set_visual(visual);
    }

    pub fn with_theme_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.theme_key_prefix = Some(prefix.into());
        self
    }

    pub fn set_theme_prefix(&mut self, prefix: impl Into<String>) {
        self.theme_key_prefix = Some(prefix.into());
    }

    pub fn theme_prefix(&self) -> Option<&str> {
        self.theme_key_prefix.as_deref()
    }

    pub fn with_focused_border_style(mut self, style: Style) -> Self {
        self.focused_border_style = Some(style);
        self
    }

    pub fn set_focused_border_style(&mut self, style: Style) {
        self.focused_border_style = Some(style);
    }

    pub fn focused_border_style(&self) -> Option<Style> {
        self.focused_border_style
    }

    pub fn with_hovered_border_style(mut self, style: Style) -> Self {
        self.hovered_border_style = Some(style);
        self
    }

    pub fn set_hovered_border_style(&mut self, style: Style) {
        self.hovered_border_style = Some(style);
    }

    pub fn hovered_border_style(&self) -> Option<Style> {
        self.hovered_border_style
    }

    pub fn set_border_type(&mut self, border_type: BorderType) {
        self.border
            .set_visual(self.border.visual().clone().with_border_type(border_type));
    }

    pub fn resolved_visual(&self, theme: &Theme, focused: bool, hovered: bool) -> BorderStyle {
        let mut visual = self.border.visual().clone();
        if let Some(prefix) = &self.theme_key_prefix {
            let key = format!("{prefix}.type");
            visual = visual.with_theme_keys(theme, &[key.as_str()]);
        } else {
            visual = visual.with_theme(theme);
        }
        if focused && let Some(style) = self.focused_border_style {
            visual = visual.with_style(style);
        } else if hovered && let Some(style) = self.hovered_border_style {
            visual = visual.with_style(style);
        }
        visual
    }
}

impl<Id: Clone + Eq + Hash + 'static> std::fmt::Debug for ComponentBorder<Id> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComponentBorder")
            .field("visual", &self.visual)
            .field("title", &self.title)
            .field("top_len", &self.top_len())
            .field("bottom_len", &self.bottom_len())
            .finish()
    }
}

struct BorderBand<Id: Clone + Eq + Hash + 'static> {
    children: Vec<BorderChild<Id>>,
    layout: Box<dyn Layout<usize>>,
}

impl<Id: Clone + Eq + Hash + 'static> BorderBand<Id> {
    fn new_top() -> Self {
        Self {
            children: Vec::new(),
            layout: Box::new(BorderRowLayout::default()),
        }
    }

    fn new_bottom() -> Self {
        Self {
            children: Vec::new(),
            layout: Box::new(BorderRowLayout::default()),
        }
    }

    fn set_layout<L: Layout<usize> + 'static>(&mut self, layout: L) {
        let mut layout: Box<dyn Layout<usize>> = Box::new(layout);
        for child_id in 0..self.children.len() {
            layout.add_child(&child_id);
        }
        self.layout = layout;
    }

    fn add<W: WidgetNode<Id> + 'static>(&mut self, component: W) {
        let layout_id = self.children.len();
        self.layout.add_child(&layout_id);
        self.children.push(BorderChild {
            widget: Box::new(component),
        });
    }

    fn add_at<W: WidgetNode<Id> + 'static>(
        &mut self,
        region: crate::layouts::BorderRowRegion,
        component: W,
    ) {
        let layout_id = self.children.len();
        self.layout.add_child(&layout_id);
        if let Some(layout) = self
            .layout
            .as_any_mut()
            .downcast_mut::<crate::layouts::BorderRowLayout<usize>>()
        {
            layout.set_region(layout_id, region);
        }
        self.children.push(BorderChild {
            widget: Box::new(component),
        });
    }

    fn preferred_size(&self) -> ComponentSize {
        if self.children.is_empty() {
            return ComponentSize::default();
        }
        self.layout.preferred_size(&child_items_with_usize(&self.children))
    }

    fn child_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        self.layout
            .child_areas(area, &child_items_with_usize(&self.children))
    }
}

impl<Id: Clone + Eq + Hash + 'static> ComponentBorder<Id> {
    const TITLE_LAYOUT_ID: usize = usize::MAX;

    pub fn new() -> Self {
        Self {
            visual: BorderStyle::new(),
            title: None,
            top_band: BorderBand::new_top(),
            bottom_band: BorderBand::new_bottom(),
        }
    }

    pub fn from_style(style: BorderStyle) -> Self {
        Self {
            visual: style,
            ..Self::new()
        }
    }

    pub fn visual(&self) -> &BorderStyle {
        &self.visual
    }

    pub fn set_visual(&mut self, style: BorderStyle) {
        self.visual = style;
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = Some(title.into());
    }

    pub fn title_text(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn set_top_layout<L: Layout<usize> + 'static>(&mut self, layout: L) {
        self.top_band.set_layout(layout);
    }

    pub fn set_bottom_layout<L: Layout<usize> + 'static>(&mut self, layout: L) {
        self.bottom_band.set_layout(layout);
    }

    pub fn add_top_component<W: WidgetNode<Id> + 'static>(&mut self, component: W) {
        self.top_band.add(component);
    }

    pub fn add_top_component_at<W: WidgetNode<Id> + 'static>(
        &mut self,
        region: crate::layouts::BorderRowRegion,
        component: W,
    ) {
        self.top_band.add_at(region, component);
    }

    pub fn add_bottom_component<W: WidgetNode<Id> + 'static>(&mut self, component: W) {
        self.bottom_band.add(component);
    }

    pub fn add_bottom_component_at<W: WidgetNode<Id> + 'static>(
        &mut self,
        region: crate::layouts::BorderRowRegion,
        component: W,
    ) {
        self.bottom_band.add_at(region, component);
    }

    pub fn top_len(&self) -> usize {
        self.top_band.children.len()
    }

    pub fn bottom_len(&self) -> usize {
        self.bottom_band.children.len()
    }

    pub fn top_child(&self, index: usize) -> Option<&dyn Widget> {
        self.top_band
            .children
            .get(index)
            .map(|child| child.widget.as_ref() as &dyn Widget)
    }

    pub fn top_child_mut(&mut self, index: usize) -> Option<&mut dyn Widget> {
        self.top_band
            .children
            .get_mut(index)
            .map(|child| child.widget.as_mut() as &mut dyn Widget)
    }

    pub fn bottom_child(&self, index: usize) -> Option<&dyn Widget> {
        self.bottom_band
            .children
            .get(index)
            .map(|child| child.widget.as_ref() as &dyn Widget)
    }

    pub fn bottom_child_mut(&mut self, index: usize) -> Option<&mut dyn Widget> {
        self.bottom_band
            .children
            .get_mut(index)
            .map(|child| child.widget.as_mut() as &mut dyn Widget)
    }

    pub fn top_child_by_id(&self, id: &Id) -> Option<&dyn Widget> {
        self.top_band
            .children
            .iter()
            .find(|child| child.widget.widget_id() == id)
            .map(|child| child.widget.as_ref() as &dyn Widget)
    }

    pub fn top_child_by_id_mut(&mut self, id: &Id) -> Option<&mut dyn Widget> {
        self.top_band
            .children
            .iter_mut()
            .find(|child| child.widget.widget_id() == id)
            .map(|child| child.widget.as_mut() as &mut dyn Widget)
    }

    pub fn bottom_child_by_id(&self, id: &Id) -> Option<&dyn Widget> {
        self.bottom_band
            .children
            .iter()
            .find(|child| child.widget.widget_id() == id)
            .map(|child| child.widget.as_ref() as &dyn Widget)
    }

    pub fn bottom_child_by_id_mut(&mut self, id: &Id) -> Option<&mut dyn Widget> {
        self.bottom_band
            .children
            .iter_mut()
            .find(|child| child.widget.widget_id() == id)
            .map(|child| child.widget.as_mut() as &mut dyn Widget)
    }

    pub fn child_by_id(&self, id: &Id) -> Option<&dyn Widget> {
        self.top_child_by_id(id).or_else(|| self.bottom_child_by_id(id))
    }

    pub fn child_by_id_mut(&mut self, id: &Id) -> Option<&mut dyn Widget> {
        if let Some(index) = self
            .top_band
            .children
            .iter()
            .position(|child| child.widget.widget_id() == id)
        {
            return self.top_child_mut(index);
        }
        if let Some(index) = self
            .bottom_band
            .children
            .iter()
            .position(|child| child.widget.widget_id() == id)
        {
            return self.bottom_child_mut(index);
        }
        None
    }

    pub fn resolved_visual(&self, theme: &Theme) -> BorderStyle {
        self.visual.clone().with_theme(theme)
    }

    pub fn top_preferred_size(&self) -> ComponentSize {
        if self.title.is_none() && self.top_band.children.is_empty() {
            return ComponentSize::default();
        }
        self.top_band_layout_items()
            .iter()
            .map(|item| item.size_hint.preferred)
            .fold(ComponentSize::default(), |acc, size| {
                ComponentSize::new(
                    acc.width.saturating_add(size.width),
                    acc.height.max(size.height),
                )
            });
        self.top_band.layout.preferred_size(&self.top_band_layout_items())
    }

    pub fn bottom_preferred_size(&self) -> ComponentSize {
        self.bottom_band.preferred_size()
    }

    pub fn top_area(&self, area: Rect, visual: &BorderStyle) -> Option<Rect> {
        let height = self.top_preferred_size().height;
        if height == 0 {
            return None;
        }
        if visual.has_border() {
            Some(Rect::new(
                area.x.saturating_add(1),
                area.y,
                area.width.saturating_sub(2),
                height,
            ))
        } else {
            Some(Rect::new(area.x, area.y, area.width, height))
        }
    }

    pub fn bottom_area(&self, area: Rect, visual: &BorderStyle) -> Option<Rect> {
        let height = self.bottom_preferred_size().height;
        if height == 0 {
            return None;
        }
        if visual.has_border() {
            Some(Rect::new(
                area.x.saturating_add(1),
                area.y.saturating_add(area.height.saturating_sub(height)),
                area.width.saturating_sub(2),
                height,
            ))
        } else {
            Some(Rect::new(
                area.x,
                area.y.saturating_add(area.height.saturating_sub(height)),
                area.width,
                height,
            ))
        }
    }

    pub fn content_area(&self, area: Rect, visual: &BorderStyle) -> Option<Rect> {
        if area.width == 0 || area.height == 0 {
            return None;
        }
        let mut inner = if visual.has_border() {
            if area.width < 2 || area.height < 2 {
                return None;
            }
            Rect::new(
                area.x.saturating_add(1),
                area.y.saturating_add(1),
                area.width.saturating_sub(2),
                area.height.saturating_sub(2),
            )
        } else {
            area
        };

        let top = self.top_preferred_size().height;
        let bottom = self.bottom_preferred_size().height;
        let top_extra = if visual.has_border() { top.saturating_sub(1) } else { top };
        let bottom_extra = if visual.has_border() {
            bottom.saturating_sub(1)
        } else {
            bottom
        };
        inner.y = inner.y.saturating_add(top_extra);
        inner.height = inner
            .height
            .saturating_sub(top_extra.saturating_add(bottom_extra));
        if inner.width == 0 || inner.height == 0 {
            None
        } else {
            Some(inner)
        }
    }

    pub fn top_child_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        self
            .top_band
            .layout
            .child_areas(area, &self.top_band_layout_items())
            .into_iter()
            .filter(|(index, _)| *index != Self::TITLE_LAYOUT_ID)
            .collect()
    }

    pub fn bottom_child_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        self.bottom_band.child_areas(area)
    }

    pub fn render_top_band(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        ctx: &ComponentContext,
        visual: &BorderStyle,
        theme: &Theme,
        focused: bool,
        body_background: Color,
    ) {
        self.render_band_base(frame, area, visual, theme, focused);
        let text_style = title_text_style(theme, focused, visual, body_background);
        for (index, child_area) in self
            .top_band
            .layout
            .child_areas(area, &self.top_band_layout_items())
        {
            if index == Self::TITLE_LAYOUT_ID && self.title.is_some() {
                if let Some(text) = &self.title {
                    Paragraph::new(Line::from(Span::styled(text.clone(), text_style)))
                        .alignment(Alignment::Left)
                        .render(child_area, frame.buffer_mut());
                }
            } else {
                if let Some(child) = self.top_band.children.get(index) {
                    child.widget.render_with_context(
                        frame,
                        child_area,
                        &self.band_child_context(ctx, theme, focused, visual, area),
                    );
                }
            }
        }
    }

    pub fn render_bottom_band(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        ctx: &ComponentContext,
        visual: &BorderStyle,
        theme: &Theme,
        focused: bool,
    ) {
        self.render_band_base(frame, area, visual, theme, focused);
        let band_ctx = self.band_child_context(ctx, theme, focused, visual, area);
        for (index, child_area) in self.bottom_band.child_areas(area) {
            if let Some(child) = self.bottom_band.children.get(index) {
                child.widget.render_with_context(frame, child_area, &band_ctx);
            }
        }
    }

    fn band_child_context(
        &self,
        ctx: &ComponentContext,
        theme: &Theme,
        focused: bool,
        visual: &BorderStyle,
        area: Rect,
    ) -> ComponentContext {
        if visual.border_type() == BorderType::Inset {
            let mut title_theme = theme.clone();
            let titlebar = if focused {
                theme.fgbg_or_default(THEME_PANE_TITLEBAR_FOCUS)
            } else {
                theme.fgbg_or_default(THEME_PANE_TITLEBAR)
            };
            title_theme.set(THEME_NORMAL, ThemeValue::FgBg(titlebar));
            title_theme.set(THEME_DATAENTRY_BACKGROUND, ThemeValue::Color(titlebar.bg));
            title_theme.set("system.input.default.bg", ThemeValue::Color(titlebar.bg));
            title_theme.set("system.input.focus.bg", ThemeValue::Color(titlebar.bg));
            title_theme.set("system.select.default.bg", ThemeValue::Color(titlebar.bg));
            let mut next = ctx.clone().with_theme(title_theme);
            let gradient = if focused {
                resolve_gradient(
                    theme,
                    THEME_PANE_TITLEBAR_FOCUS_GRADIENT_START,
                    THEME_PANE_TITLEBAR_FOCUS_GRADIENT_END,
                )
            } else {
                resolve_gradient(
                    theme,
                    THEME_PANE_TITLEBAR_GRADIENT_START,
                    THEME_PANE_TITLEBAR_GRADIENT_END,
                )
            };
            if let Some((start, end)) = gradient {
                next = next.with_horizontal_gradient(HorizontalGradient { area, start, end });
            }
            next
        } else {
            ctx.clone()
        }
    }

    fn render_band_base(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        visual: &BorderStyle,
        theme: &Theme,
        focused: bool,
    ) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let buf = frame.buffer_mut();
        match visual.border_type() {
            BorderType::None => {}
            BorderType::Inset => {
                let titlebar = if focused {
                    theme.fgbg_or_default(THEME_PANE_TITLEBAR_FOCUS)
                } else {
                    theme.fgbg_or_default(THEME_PANE_TITLEBAR)
                };
                let theme_fg_gradient = if focused {
                    resolve_gradient(
                        theme,
                        THEME_PANE_TITLEBAR_FOCUS_GRADIENT_START,
                        THEME_PANE_TITLEBAR_FOCUS_GRADIENT_END,
                    )
                } else {
                    resolve_gradient(
                        theme,
                        THEME_PANE_TITLEBAR_GRADIENT_START,
                        THEME_PANE_TITLEBAR_GRADIENT_END,
                    )
                };
                for y in area.y..area.y.saturating_add(area.height) {
                    for (offset, x) in (area.x..area.x.saturating_add(area.width)).enumerate() {
                        let mut style = Style::default()
                            .fg(titlebar.fg)
                            .bg(titlebar.bg);
                        let fg_gradient = if focused {
                            visual.inset_focus_fg_gradient().or_else(|| visual.inset_fg_gradient())
                        } else {
                            visual.inset_fg_gradient()
                        };
                        if let Some((start, end)) = fg_gradient {
                            style = style.fg(interpolate_color(
                                start,
                                end,
                                offset as u16,
                                area.width,
                            ));
                        }
                        let bg_gradient = if focused {
                            visual
                                .inset_focus_bg_gradient()
                                .or(theme_fg_gradient)
                                .or_else(|| visual.inset_bg_gradient())
                        } else {
                            visual.inset_bg_gradient().or(theme_fg_gradient)
                        };
                        if let Some((start, end)) = bg_gradient {
                            style = style.bg(interpolate_color(
                                start,
                                end,
                                offset as u16,
                                area.width,
                            ));
                        }
                        if let Some(cell) = buf.cell_mut((x, y)) {
                            cell.set_symbol(" ");
                            cell.set_style(style);
                        }
                    }
                }
            }
            _ => {
                let symbol = visual.border_type().horizontal_symbol();
                for y in area.y..area.y.saturating_add(area.height) {
                    for x in area.x..area.x.saturating_add(area.width) {
                        buf.set_string(x, y, symbol, visual.style());
                    }
                }
            }
        }
    }

    fn top_band_layout_items(&self) -> Vec<LayoutItem<usize>> {
        let mut items = Vec::new();
        if let Some(text) = &self.title {
            items.push(LayoutItem {
                id: Self::TITLE_LAYOUT_ID,
                size_hint: SizeHint::fixed(ComponentSize::new(
                    screen_width(text).min(u16::MAX as usize) as u16,
                    1,
                )),
            });
        }
        for item in child_items_with_usize(&self.top_band.children).into_iter() {
            items.push(LayoutItem {
                id: item.id,
                size_hint: item.size_hint,
            });
        }
        items
    }
}

impl<Id: Clone + Eq + Hash + 'static> Default for ComponentBorder<Id> {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for BorderStyle {
    fn default() -> Self {
        Self::new()
    }
}

fn title_text_style(
    theme: &Theme,
    focused: bool,
    visual: &BorderStyle,
    body_background: Color,
) -> Style {
    match visual.border_type() {
        BorderType::Inset => {
            let title = if focused {
                theme.fgbg_or_default(THEME_PANE_TITLE_FOCUS)
            } else {
                theme.fgbg_or_default(THEME_PANE_TITLE)
            };
            Style::default().fg(title.fg)
        }
        BorderType::None => Style::default()
            .fg(theme.fgbg_or_default(THEME_NORMAL).fg)
            .bg(body_background),
        _ => Style::default()
            .fg(visual.style().fg.unwrap_or(Color::White))
            .bg(body_background),
    }
}

fn child_items_with_usize<Id: Clone + Eq + Hash + 'static>(
    children: &[BorderChild<Id>],
) -> Vec<LayoutItem<usize>> {
    children
        .iter()
        .enumerate()
        .map(|(index, child)| LayoutItem {
            id: index,
            size_hint: child.widget.size_hint(),
        })
        .collect()
}

fn resolve_gradient(theme: &Theme, start_key: &str, end_key: &str) -> Option<(Color, Color)> {
    Some((theme.resolve_color(start_key)?, theme.resolve_color(end_key)?))
}

fn interpolate_color(start: Color, end: Color, index: u16, width: u16) -> Color {
    if width <= 1 {
        return start;
    }
    let (sr, sg, sb) = color_to_rgb(start);
    let (er, eg, eb) = color_to_rgb(end);
    let t = index as f32 / (width.saturating_sub(1)) as f32;
    Color::Rgb(
        lerp_u8(sr, er, t),
        lerp_u8(sg, eg, t),
        lerp_u8(sb, eb, t),
    )
}

fn lerp_u8(start: u8, end: u8, t: f32) -> u8 {
    (start as f32 + (end as f32 - start as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn color_to_rgb(color: Color) -> (u8, u8, u8) {
    match color {
        Color::Reset => (0, 0, 0),
        Color::Black => (0, 0, 0),
        Color::Red => (205, 49, 49),
        Color::Green => (13, 188, 121),
        Color::Yellow => (229, 229, 16),
        Color::Blue => (36, 114, 200),
        Color::Magenta => (188, 63, 188),
        Color::Cyan => (17, 168, 205),
        Color::Gray => (229, 229, 229),
        Color::DarkGray => (102, 102, 102),
        Color::LightRed => (241, 76, 76),
        Color::LightGreen => (35, 209, 139),
        Color::LightYellow => (245, 245, 67),
        Color::LightBlue => (59, 142, 234),
        Color::LightMagenta => (214, 112, 214),
        Color::LightCyan => (41, 184, 219),
        Color::White => (255, 255, 255),
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Indexed(i) => indexed_color_to_rgb(i),
    }
}

fn indexed_color_to_rgb(index: u8) -> (u8, u8, u8) {
    match index {
        0 => (0, 0, 0),
        1 => (128, 0, 0),
        2 => (0, 128, 0),
        3 => (128, 128, 0),
        4 => (0, 0, 128),
        5 => (128, 0, 128),
        6 => (0, 128, 128),
        7 => (192, 192, 192),
        8 => (128, 128, 128),
        9 => (255, 0, 0),
        10 => (0, 255, 0),
        11 => (255, 255, 0),
        12 => (0, 0, 255),
        13 => (255, 0, 255),
        14 => (0, 255, 255),
        15 => (255, 255, 255),
        16..=231 => {
            let idx = index - 16;
            let r = idx / 36;
            let g = (idx % 36) / 6;
            let b = idx % 6;
            let scale = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            (scale(r), scale(g), scale(b))
        }
        232..=255 => {
            let shade = 8 + (index - 232) * 10;
            (shade, shade, shade)
        }
    }
}
