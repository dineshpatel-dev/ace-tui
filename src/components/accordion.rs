use std::hash::Hash;

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::widgets::Widget as _;

use crate::components::border::{BorderStyle, BorderType, ControlChrome};
use crate::system::Id as CoreId;
use crate::text::screen_width;
use crate::themes::{THEME_NORMAL, Theme, ThemeScope, ThemeValue};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeConstraint, SizeHint, ThemeBinding, Themed, UiAction, UiRawEvent, WidgetNode,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AccordionTitleAlignment {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AccordionIconPosition {
    Left,
    #[default]
    Right,
}

pub struct Accordion<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    title: String,
    open: bool,
    show_icon: bool,
    title_alignment: AccordionTitleAlignment,
    icon_position: AccordionIconPosition,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    hovered_title: bool,
    theme_binding: ThemeBinding,
    theme_scope: ThemeScope,
    content: Option<Box<dyn WidgetNode<Id>>>,
}

impl<Id: Clone + Eq + Hash + 'static> Accordion<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            title: String::new(),
            open: false,
            show_icon: true,
            title_alignment: AccordionTitleAlignment::Left,
            icon_position: AccordionIconPosition::Right,
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.accordion.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            hovered_title: false,
            theme_binding: ThemeBinding::default(),
            theme_scope: ThemeScope::new("system.accordion"),
            content: None,
        }
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme);
        self
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn with_open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn with_title_alignment(mut self, alignment: AccordionTitleAlignment) -> Self {
        self.title_alignment = alignment;
        self
    }

    pub fn with_icon_position(mut self, position: AccordionIconPosition) -> Self {
        self.icon_position = position;
        self
    }

    pub fn with_show_icon(mut self, show_icon: bool) -> Self {
        self.show_icon = show_icon;
        self
    }

    pub fn with_no_border(mut self) -> Self {
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_border_type(BorderType::None),
        );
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

    pub fn with_content<W: WidgetNode<Id> + 'static>(mut self, content: W) -> Self {
        self.content = Some(Box::new(content));
        self
    }

    pub fn set_theme_attr(&mut self, state: &str, item: &str, value: ThemeValue) {
        self.theme_scope.set_attr(state, item, value);
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    fn title_area(&self, area: Rect) -> Option<Rect> {
        if area.width == 0 || area.height == 0 {
            return None;
        }
        Some(Rect::new(area.x, area.y, area.width, 1))
    }

    fn content_outer_area(&self, area: Rect) -> Option<Rect> {
        if !self.open || area.height <= 1 {
            return None;
        }
        Some(Rect::new(
            area.x,
            area.y.saturating_add(1),
            area.width,
            area.height.saturating_sub(1),
        ))
    }

    fn child_area(&self, area: Rect) -> Option<Rect> {
        let outer = self.content_outer_area(area)?;
        if outer.width <= 2 || outer.height <= 1 {
            return None;
        }
        Some(Rect::new(
            outer.x.saturating_add(1),
            outer.y,
            outer.width.saturating_sub(2),
            outer.height.saturating_sub(1),
        ))
    }

    fn icon_glyph(&self, theme: &Theme) -> String {
        if !self.show_icon {
            return String::new();
        }
        if self.open {
            self.theme_scope
                .text_or(theme, "icon.open.glyph", "\u{25BE}")
        } else {
            let fallback = match self.icon_position {
                AccordionIconPosition::Left => "\u{25B8}",
                AccordionIconPosition::Right => "\u{25C2}",
            };
            self.theme_scope
                .text_or(theme, "icon.closed.glyph", fallback)
        }
    }

    fn title_style(&self, theme: &Theme) -> Style {
        let state = if self.focused {
            "focus"
        } else if self.hovered_title {
            "highlighted"
        } else {
            "default"
        };
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        Style::default()
            .fg(self
                .theme_scope
                .color_or(theme, &format!("{state}.fg"), normal.fg))
            .bg(self
                .theme_scope
                .color_or(theme, &format!("{state}.bg"), normal.bg))
    }

    fn icon_style(&self, theme: &Theme, fallback: Style) -> Style {
        let state = if self.focused {
            "focus"
        } else if self.hovered_title {
            "highlighted"
        } else {
            "default"
        };
        fallback
            .fg(self.theme_scope.color_or(
                theme,
                &format!("icon.{state}.fg"),
                fallback.fg.unwrap_or(Color::White),
            ))
            .bg(self.theme_scope.color_or(
                theme,
                &format!("icon.{state}.bg"),
                fallback.bg.unwrap_or(Color::Black),
            ))
    }

    fn draw_title_row(&self, buf: &mut Buffer, area: Rect, theme: &Theme) {
        let style = self.title_style(theme);
        let icon_style = self.icon_style(theme, style);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let base_style = Style::default().fg(normal.fg).bg(normal.bg);
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(" ");
                cell.set_style(base_style);
            }
        }
        if area.width == 0 {
            return;
        }

        let (title_band, padded) = if area.width >= 3 {
            let edge_style = Style::default()
                .fg(style.bg.unwrap_or(normal.bg))
                .bg(normal.bg);
            let (left_symbol, right_symbol) = ("\u{2590}", "\u{258C}");
            if let Some(cell) = buf.cell_mut((area.x, area.y)) {
                cell.set_symbol(left_symbol);
                cell.set_style(edge_style);
            }
            if let Some(cell) =
                buf.cell_mut((area.x.saturating_add(area.width.saturating_sub(1)), area.y))
            {
                cell.set_symbol(right_symbol);
                cell.set_style(edge_style);
            }
            let band = Rect::new(
                area.x.saturating_add(1),
                area.y,
                area.width.saturating_sub(2),
                area.height,
            );
            for x in band.x..band.x.saturating_add(band.width) {
                if let Some(cell) = buf.cell_mut((x, band.y)) {
                    cell.set_symbol(" ");
                    cell.set_style(style);
                }
            }
            let inner = if band.width > 2 {
                Rect::new(
                    band.x.saturating_add(1),
                    band.y,
                    band.width.saturating_sub(2),
                    band.height,
                )
            } else {
                band
            };
            (band, inner)
        } else {
            for x in area.x..area.x.saturating_add(area.width) {
                if let Some(cell) = buf.cell_mut((x, area.y)) {
                    cell.set_symbol(" ");
                    cell.set_style(style);
                }
            }
            (area, area)
        };
        if title_band.width == 0 || padded.width == 0 {
            return;
        }

        let icon = self.icon_glyph(theme);
        let icon_width = screen_width(&icon).min(u16::MAX as usize) as u16;
        let gap = if self.show_icon && !icon.is_empty() {
            1
        } else {
            0
        };

        let mut text_area = padded;
        let mut icon_x = padded.x;
        if self.show_icon && icon_width > 0 && padded.width >= icon_width {
            match self.icon_position {
                AccordionIconPosition::Left => {
                    icon_x = padded.x;
                    text_area.x = text_area.x.saturating_add(icon_width.saturating_add(gap));
                    text_area.width = text_area
                        .width
                        .saturating_sub(icon_width.saturating_add(gap));
                }
                AccordionIconPosition::Right => {
                    icon_x = padded
                        .x
                        .saturating_add(padded.width.saturating_sub(icon_width));
                    text_area.width = text_area
                        .width
                        .saturating_sub(icon_width.saturating_add(gap));
                }
            }
        }

        if self.show_icon && icon_width > 0 {
            Paragraph::new(Line::from(Span::styled(icon, icon_style)))
                .alignment(match self.icon_position {
                    AccordionIconPosition::Left => Alignment::Left,
                    AccordionIconPosition::Right => Alignment::Right,
                })
                .render(Rect::new(icon_x, area.y, icon_width, 1), buf);
        }

        let alignment = match self.title_alignment {
            AccordionTitleAlignment::Left => Alignment::Left,
            AccordionTitleAlignment::Center => Alignment::Center,
            AccordionTitleAlignment::Right => Alignment::Right,
        };
        Paragraph::new(Line::from(Span::styled(self.title.clone(), style)))
            .alignment(alignment)
            .render(text_area, buf);
    }

    fn draw_open_chrome(&self, buf: &mut Buffer, area: Rect, theme: &Theme, border: &BorderStyle) {
        let Some(outer) = self.content_outer_area(area) else {
            return;
        };
        if outer.width < 2 || outer.height == 0 {
            return;
        }
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let title_bg = self.title_style(theme).bg.unwrap_or(normal.bg);
        let style = border
            .style()
            .fg(title_bg)
            .bg(border.style().bg.unwrap_or(normal.bg));
        let kind = BorderType::Rounded;
        let left = outer.x;
        let right = outer.x.saturating_add(outer.width.saturating_sub(1));
        let bottom = outer.y.saturating_add(outer.height.saturating_sub(1));

        if outer.height >= 2 {
            for y in outer.y..bottom {
                buf.set_string(left, y, kind.vertical_symbol(), style);
                if right > left {
                    buf.set_string(right, y, kind.vertical_symbol(), style);
                }
            }
        }
        if outer.width >= 2 {
            buf.set_string(left, bottom, kind.bottom_left_corner_symbol(), style);
            if right > left {
                buf.set_string(right, bottom, kind.bottom_right_symbol(), style);
            }
            for x in left.saturating_add(1)..right {
                buf.set_string(x, bottom, kind.horizontal_symbol(), style);
            }
        }
    }

    fn toggle(&mut self, bus: &mut crate::system::EventBus)
    where
        Id: Into<CoreId>,
    {
        self.open = !self.open;
        bus.publish(UiAction::AccordionToggled {
            id: self.id.clone().into(),
            open: self.open,
        });
        if let Some(content) = self.content.as_mut() {
            content.set_focused(self.open && self.focused);
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for Accordion<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for Accordion<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if let Some(content) = self.content.as_mut() {
            content.set_focused(focused && self.open);
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for Accordion<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.theme_binding.set_merged_theme(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> HandleEvent for Accordion<Id> {
    fn handle_event(
        &mut self,
        area: Rect,
        event: UiRawEvent,
        bus: &mut crate::system::EventBus,
    ) -> EventResult {
        match event {
            UiRawEvent::Activate => {
                self.toggle(bus);
                EventResult::Handled
            }
            UiRawEvent::KeyPress(KeyEvent {
                code: KeyCode::Enter | KeyCode::Char(' '),
                ..
            }) => {
                self.toggle(bus);
                EventResult::Handled
            }
            UiRawEvent::MouseMove { column, row } => {
                self.hovered_title = self
                    .title_area(area)
                    .is_some_and(|title_area| point_in_rect(column, row, title_area));
                if self.open
                    && let Some(child_area) = self.child_area(area)
                    && let Some(content) = self.content.as_mut()
                    && content.handles_pointer(child_area, column, row)
                {
                    return content.handle_event(child_area, event, bus);
                }
                if self.hovered_title {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                if self
                    .title_area(area)
                    .is_some_and(|title_area| point_in_rect(column, row, title_area))
                {
                    self.toggle(bus);
                    return EventResult::Handled;
                }
                if self.open
                    && let Some(child_area) = self.child_area(area)
                    && let Some(content) = self.content.as_mut()
                    && content.handles_pointer(child_area, column, row)
                {
                    return content.handle_event(child_area, event, bus);
                }
                EventResult::Bubble
            }
            _ => {
                if self.open
                    && let Some(child_area) = self.child_area(area)
                    && let Some(content) = self.content.as_mut()
                {
                    return content.handle_event(child_area, event, bus);
                }
                EventResult::Bubble
            }
        }
    }

    fn handle_hotkey(&mut self, key: KeyEvent, bus: &mut crate::system::EventBus) -> EventResult {
        if let Some(content) = self.content.as_mut() {
            let result = content.handle_hotkey(key, bus);
            if result.is_consumed() {
                return result;
            }
        }
        EventResult::Bubble
    }

    fn handle_action(&mut self, action: &UiAction) {
        if let Some(content) = self.content.as_mut() {
            content.handle_action(action);
        }
    }

    fn drain_actions(&mut self) -> Vec<UiAction> {
        if let Some(content) = self.content.as_mut() {
            content.drain_actions()
        } else {
            Vec::new()
        }
    }

    fn handles_pointer(&self, area: Rect, column: u16, row: u16) -> bool {
        self.title_area(area)
            .is_some_and(|title_area| point_in_rect(column, row, title_area))
            || (self.open
                && self
                    .child_area(area)
                    .zip(self.content.as_ref())
                    .is_some_and(|(child_area, content)| {
                        content.handles_pointer(child_area, column, row)
                    }))
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for Accordion<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme_binding.resolve(&ctx.theme);
        let border = self
            .chrome
            .resolved_visual(&theme, self.focused, self.hovered_title);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let body_style = Style::default().fg(normal.fg).bg(normal.bg);
        for y in area.y..area.y.saturating_add(area.height) {
            for x in area.x..area.x.saturating_add(area.width) {
                if let Some(cell) = frame.buffer_mut().cell_mut((x, y)) {
                    cell.set_symbol(" ");
                    cell.set_style(body_style);
                }
            }
        }
        if let Some(title_area) = self.title_area(area) {
            self.draw_title_row(frame.buffer_mut(), title_area, &theme);
        }
        if self.open {
            self.draw_open_chrome(frame.buffer_mut(), area, &theme, &border);
            if let Some(child_area) = self.child_area(area)
                && let Some(content) = self.content.as_ref()
            {
                content.render_with_context(frame, child_area, &ctx.clone().with_theme(theme));
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for Accordion<Id> {
    fn size_hint(&self) -> SizeHint {
        let icon_width = if self.show_icon { 2 } else { 0 };
        let title_width = screen_width(&self.title).min(u16::MAX as usize) as u16;
        let mut width = title_width.saturating_add(icon_width).max(4);
        let mut height: u16 = 1;
        if self.open
            && let Some(content) = self.content.as_ref()
        {
            let child = content.size_hint().preferred;
            width = width.max(child.width.saturating_add(2));
            height = height.saturating_add(child.height.saturating_add(1));
        }
        let preferred = self
            .size_constraint
            .apply_to(ComponentSize::new(width, height.max(1)));
        SizeHint::fixed(preferred)
    }
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}
