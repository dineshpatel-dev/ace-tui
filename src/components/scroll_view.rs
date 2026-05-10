use std::hash::Hash;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::components::border::{BorderStyle, BorderType, ControlChrome};
use crate::components::scroll_pane::{
    ScrollActionKind, ScrollArrowHit, ScrollDragState, ScrollHitFlash, ScrollPaneState,
    ScrollThumbHit, ScrollTrackHit, build_scroll_action, build_scroll_action_step,
    drag_scroll_to_offset, draw_scroll_pane, new_scroll_hit_flash, render_scroll_hit_flash,
    scroll_action_offset, scroll_arrow_hit, scroll_corner_hit, scroll_track_hit, start_scroll_drag,
};
use crate::system::EventBus;
use crate::text::screen_width;
use crate::themes::{THEME_BORDER_TYPE, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, ThemeBinding, Themed, UiAction, UiRawEvent,
};

#[derive(Clone, Debug)]
pub struct ScrollView<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    title: String,
    lines: Vec<String>,
    vertical: bool,
    horizontal: bool,
    y_offset: usize,
    x_offset: usize,
    focused: bool,
    chrome: ControlChrome<Id>,
    scroll_drag: Option<ScrollDragState>,
    scroll_hit_flash: Option<ScrollHitFlash>,
    theme_binding: ThemeBinding,
}

impl<Id: Clone + Eq + Hash + 'static> ScrollView<Id> {
    pub fn new(
        id: Id,
        title: impl Into<String>,
        lines: Vec<String>,
        vertical: bool,
        horizontal: bool,
    ) -> Self {
        Self {
            id,
            title: title.into(),
            lines,
            vertical,
            horizontal,
            y_offset: 0,
            x_offset: 0,
            focused: false,
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.scrollview.border"),
            scroll_drag: None,
            scroll_hit_flash: None,
            theme_binding: ThemeBinding::default(),
        }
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

    fn border_type(&self, ctx: &ComponentContext) -> BorderType {
        let theme = self.theme_binding.resolve(&ctx.theme);
        BorderType::from_theme_value(&theme.text_or_default(THEME_BORDER_TYPE, "rounded"))
    }

    fn content_area(&self, area: Rect, border_type: BorderType) -> Option<Rect> {
        let visual = self.chrome.visual().clone().with_border_type(border_type);
        self.chrome.border().content_area(area, &visual)
    }

    fn scroll_pane_state(&self) -> ScrollPaneState {
        let total_cols = self
            .lines
            .iter()
            .map(|s| screen_width(s))
            .max()
            .unwrap_or(0);
        ScrollPaneState {
            offset: self.y_offset,
            total_items: self.lines.len(),
            window_items: 0,
            x_offset: self.x_offset,
            total_cols,
            window_cols: 0,
            rail_style: Style::default(),
            thumb_style: Style::default(),
            show_scrollbar: self.vertical,
            show_horizontal_scrollbar: self.horizontal,
            vertical_arrow_up: "\u{25B2}".to_string(),
            vertical_arrow_down: "\u{25BC}".to_string(),
            vertical_track: ":".to_string(),
            vertical_thumb: "\u{2590}".to_string(),
            horizontal_arrow_left: "\u{25C4}".to_string(),
            horizontal_arrow_right: "\u{25BA}".to_string(),
            horizontal_track: "\u{2500}".to_string(),
            horizontal_thumb: "\u{2584}".to_string(),
            corner_glyph: "\u{2518}".to_string(),
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for ScrollView<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for ScrollView<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for ScrollView<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        self.theme_binding.set_merged_theme(theme);
    }
}

impl<Id> HandleEvent for ScrollView<Id>
where
    Id: Clone + Eq + Hash + 'static + Into<crate::system::Id>,
{
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        let border_type = BorderType::from_theme_value(
            &self
                .theme_binding
                .resolve(&Theme::default())
                .text_or_default(THEME_BORDER_TYPE, "rounded"),
        );
        match event {
            UiRawEvent::KeyPress(key) if self.focused => match key.code {
                crossterm::event::KeyCode::Up if self.vertical => {
                    let pane = self.scroll_pane_state();
                    bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Up));
                    EventResult::Handled
                }
                crossterm::event::KeyCode::Down if self.vertical => {
                    let pane = self.scroll_pane_state();
                    bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Down));
                    EventResult::Handled
                }
                crossterm::event::KeyCode::Left if self.horizontal => {
                    let pane = self.scroll_pane_state();
                    bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Left));
                    EventResult::Handled
                }
                crossterm::event::KeyCode::Right if self.horizontal => {
                    let pane = self.scroll_pane_state();
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        ScrollActionKind::Right,
                    ));
                    EventResult::Handled
                }
                _ => EventResult::Bubble,
            },
            UiRawEvent::ScrollUp { .. } if self.vertical => {
                let pane = self.scroll_pane_state();
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Up,
                    3,
                ));
                EventResult::Handled
            }
            UiRawEvent::ScrollDown { .. } if self.vertical => {
                let pane = self.scroll_pane_state();
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Down,
                    3,
                ));
                EventResult::Handled
            }
            UiRawEvent::ScrollLeft { .. } if self.horizontal => {
                let pane = self.scroll_pane_state();
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Left,
                    3,
                ));
                EventResult::Handled
            }
            UiRawEvent::ScrollRight { .. } if self.horizontal => {
                let pane = self.scroll_pane_state();
                bus.publish(build_scroll_action_step(
                    &self.id,
                    &pane,
                    ScrollActionKind::Right,
                    3,
                ));
                EventResult::Handled
            }
            UiRawEvent::MouseDown { column, row } => {
                let Some(content) = self.content_area(area, border_type) else {
                    return EventResult::Bubble;
                };
                let pane = self
                    .scroll_pane_state()
                    .with_window_size(content.height as usize, content.width as usize);
                self.scroll_hit_flash = new_scroll_hit_flash(content, &pane, column, row);
                if scroll_corner_hit(content, &pane, column, row) {
                    bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Down));
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        ScrollActionKind::Right,
                    ));
                    return EventResult::Handled;
                }
                if let Some(drag) = start_scroll_drag(content, &pane, column, row) {
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        ScrollActionKind::DragStart(match drag.target {
                            ScrollThumbHit::Vertical => crate::traits::ScrollAxis::Vertical,
                            ScrollThumbHit::Horizontal => crate::traits::ScrollAxis::Horizontal,
                        }),
                    ));
                    if let Some(offset) = drag_scroll_to_offset(content, &pane, drag, column, row) {
                        let mut next = pane.clone();
                        match drag.target {
                            ScrollThumbHit::Vertical => next.offset = offset,
                            ScrollThumbHit::Horizontal => next.x_offset = offset,
                        }
                        bus.publish(build_scroll_action(
                            &self.id,
                            &next,
                            ScrollActionKind::Dragged(match drag.target {
                                ScrollThumbHit::Vertical => crate::traits::ScrollAxis::Vertical,
                                ScrollThumbHit::Horizontal => crate::traits::ScrollAxis::Horizontal,
                            }),
                        ));
                    }
                    self.scroll_drag = Some(drag);
                    return EventResult::Handled;
                }
                if let Some(hit) = scroll_arrow_hit(content, &pane, column, row) {
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        match hit {
                            ScrollArrowHit::LineUp => ScrollActionKind::Up,
                            ScrollArrowHit::LineDown => ScrollActionKind::Down,
                            ScrollArrowHit::ColLeft => ScrollActionKind::Left,
                            ScrollArrowHit::ColRight => ScrollActionKind::Right,
                        },
                    ));
                    return EventResult::Handled;
                }
                if let Some(hit) = scroll_track_hit(content, &pane, column, row) {
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        match hit {
                            ScrollTrackHit::PageUp => ScrollActionKind::PageUp,
                            ScrollTrackHit::PageDown => ScrollActionKind::PageDown,
                            ScrollTrackHit::PageLeft => ScrollActionKind::PageLeft,
                            ScrollTrackHit::PageRight => ScrollActionKind::PageRight,
                        },
                    ));
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseDrag { column, row } => {
                let Some(drag) = self.scroll_drag else {
                    return EventResult::Bubble;
                };
                let Some(content) = self.content_area(area, border_type) else {
                    return EventResult::Bubble;
                };
                let pane = self
                    .scroll_pane_state()
                    .with_window_size(content.height as usize, content.width as usize);
                if let Some(offset) = drag_scroll_to_offset(content, &pane, drag, column, row) {
                    let mut next = pane.clone();
                    match drag.target {
                        ScrollThumbHit::Vertical => next.offset = offset,
                        ScrollThumbHit::Horizontal => next.x_offset = offset,
                    }
                    bus.publish(build_scroll_action(
                        &self.id,
                        &next,
                        ScrollActionKind::Dragged(match drag.target {
                            ScrollThumbHit::Vertical => crate::traits::ScrollAxis::Vertical,
                            ScrollThumbHit::Horizontal => crate::traits::ScrollAxis::Horizontal,
                        }),
                    ));
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseUp { .. } => {
                if let Some(drag) = self.scroll_drag {
                    let pane = self.scroll_pane_state();
                    bus.publish(build_scroll_action(
                        &self.id,
                        &pane,
                        ScrollActionKind::DragEnd(match drag.target {
                            ScrollThumbHit::Vertical => crate::traits::ScrollAxis::Vertical,
                            ScrollThumbHit::Horizontal => crate::traits::ScrollAxis::Horizontal,
                        }),
                    ));
                }
                self.scroll_drag = None;
                EventResult::Bubble
            }
            _ => EventResult::Bubble,
        }
    }

    fn handle_action(&mut self, action: &UiAction) {
        let id = self.id.clone().into();
        if let Some((axis, value)) = scroll_action_offset(action, &id) {
            match axis {
                crate::traits::ScrollAxis::Vertical => self.y_offset = value,
                crate::traits::ScrollAxis::Horizontal => self.x_offset = value,
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for ScrollView<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let theme = self.theme_binding.resolve(&ctx.theme);
        let border_kind = self.border_type(ctx);
        let border_colors = if self.focused {
            theme.fgbg_or_default(crate::themes::THEME_BORDER_FOCUS)
        } else {
            theme.fgbg_or_default(crate::themes::THEME_BORDER)
        };
        let border = self
            .chrome
            .visual()
            .clone()
            .with_border_type(border_kind)
            .with_style(Style::default().fg(border_colors.fg))
            .with_title(if border_kind.has_border() {
                self.title.clone()
            } else {
                String::new()
            })
            .with_theme(&theme);
        let Some(inner) = border.render(frame, area) else {
            return;
        };
        let pane = self
            .scroll_pane_state()
            .with_theme(&theme, self.focused)
            .with_window_size(inner.height as usize, inner.width as usize);
        draw_scroll_pane(frame, inner, &pane, |f, content, y_range, x_range| {
            let width = x_range.1.saturating_sub(x_range.0);
            let text = self.lines[y_range.0..y_range.1.min(self.lines.len())]
                .iter()
                .map(|s| Line::from(s.chars().skip(x_range.0).take(width).collect::<String>()))
                .collect::<Vec<_>>();
            f.render_widget(Paragraph::new(text), content);
        });
        render_scroll_hit_flash(frame.buffer_mut(), self.scroll_hit_flash);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for ScrollView<Id> {
    fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
            let border_type = BorderType::from_theme_value(
                &self
                    .theme_binding
                    .resolve(&Theme::default())
                    .text_or_default(THEME_BORDER_TYPE, "rounded"),
            );
            ComponentSize::new(40, if border_type.has_border() { 8 } else { 6 })
        })
    }
}
