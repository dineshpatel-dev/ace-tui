use std::hash::Hash;
use std::time::{Duration, Instant};

use crossterm::event::{
    Event as TerminalEvent, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::components::pane::Pane;
use crate::system::{
    EventBus, Id as SystemId, SharedUiLogger, ToastManager, TooltipManager, push_ui_logger,
    render_tooltip,
};
use crate::themes::{THEME_NORMAL, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, ThemeBinding, Themed, ToastKind, UiAction, UiRawEvent, Widget,
};

type ActionHandler<Id, C> = Box<dyn FnMut(&mut AppRoot<Id, C>, &UiAction)>;
type IdleHandler<Id, C> = Box<dyn FnMut(&mut AppRoot<Id, C>)>;

#[derive(Clone, Copy, Debug)]
struct ScrollArrowRepeat {
    column: u16,
    row: u16,
    next_at: Instant,
}

pub struct AppRoot<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> {
    id: Id,
    title: Option<String>,
    theme_binding: ThemeBinding,
    child: C,
    action_handlers: Vec<ActionHandler<Id, C>>,
    idle_handlers: Vec<IdleHandler<Id, C>>,
    should_quit: bool,
    event_bus: EventBus,
    tooltip: TooltipManager<Id>,
    repeat_candidate: Option<(u16, u16)>,
    scroll_repeat: Option<ScrollArrowRepeat>,
    /// Stack of currently open overlays (popup, modal, etc.) keyed by source Id.
    /// Registered via `UiAction::OverlayChanged { rect: Some(_) }`, removed via `rect: None`.
    overlay_stack: Vec<(crate::system::Id, Rect)>,
    toast_manager: ToastManager,
    logger: Option<SharedUiLogger>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppEventResult {
    /// Event processed and visual state changed — redraw needed.
    Continue,
    /// Event processed but nothing visual changed — skip redraw.
    NoRedraw,
    Quit,
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> AppRoot<Id, C> {
    pub fn new(id: Id, child: C) -> Self {
        Self {
            id,
            title: None,
            theme_binding: ThemeBinding::default(),
            child,
            action_handlers: Vec::new(),
            idle_handlers: Vec::new(),
            should_quit: false,
            event_bus: EventBus::new(),
            tooltip: TooltipManager::default(),
            repeat_candidate: None,
            scroll_repeat: None,
            overlay_stack: Vec::new(),
            toast_manager: ToastManager::new(),
            logger: None,
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.child.apply_theme(theme.clone());
        self.theme_binding.set_merged_theme(theme);
        self
    }

    pub fn with_logger(mut self, logger: SharedUiLogger) -> Self {
        self.logger = Some(logger);
        self
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.theme_binding.set_merged_theme(theme.clone());
        self.child.apply_theme(theme);
    }

    pub fn content_area(&self, area: Rect) -> Rect {
        if self.title.is_some() && area.height > 0 {
            Rect::new(
                area.x,
                area.y.saturating_add(1),
                area.width,
                area.height.saturating_sub(1),
            )
        } else {
            area
        }
    }

    pub fn child(&self) -> &C {
        &self.child
    }

    pub fn theme(&self) -> Theme {
        self.theme_binding.resolve(&Theme::default())
    }

    pub fn child_mut(&mut self) -> &mut C {
        &mut self.child
    }

    pub fn toast_manager(&self) -> &ToastManager {
        &self.toast_manager
    }

    pub fn toast_manager_mut(&mut self) -> &mut ToastManager {
        &mut self.toast_manager
    }

    /// Convenience shorthand: push a toast without going through the event bus.
    pub fn push_toast(
        &mut self,
        kind: ToastKind,
        message: impl Into<String>,
        duration_ms: Option<u64>,
    ) -> u64 {
        let theme = self.theme();
        self.toast_manager.push(kind, message, duration_ms, &theme)
    }

    pub fn on_action<F>(mut self, handler: F) -> Self
    where
        F: FnMut(&mut AppRoot<Id, C>, &UiAction) + 'static,
    {
        self.action_handlers.push(Box::new(handler));
        self
    }

    /// Register a callback invoked every idle tick (~16 ms when no input arrives).
    /// Use this to poll shared state and fire toasts or other side-effects.
    pub fn on_idle<F>(mut self, handler: F) -> Self
    where
        F: FnMut(&mut AppRoot<Id, C>) + 'static,
    {
        self.idle_handlers.push(Box::new(handler));
        self
    }

    pub fn on_action_if<P, F>(mut self, predicate: P, mut handler: F) -> Self
    where
        P: Fn(&UiAction) -> bool + 'static,
        F: FnMut(&mut AppRoot<Id, C>, &UiAction) + 'static,
    {
        self.action_handlers.push(Box::new(move |app, action| {
            if predicate(action) {
                handler(app, action);
            }
        }));
        self
    }

    pub fn on_action_from<F>(self, source_id: crate::system::Id, handler: F) -> Self
    where
        F: FnMut(&mut AppRoot<Id, C>, &UiAction) + 'static,
    {
        self.on_action_if(move |action| action.source_id() == &source_id, handler)
    }

    pub fn request_quit(&mut self) {
        self.should_quit = true;
    }

    pub fn show_tooltip(&mut self, id: Id, text: impl Into<String>, area: Rect) {
        self.tooltip.show(id, text, area);
    }

    pub fn hide_tooltip(&mut self) {
        self.tooltip.hide();
    }

    pub fn handle_terminal_event(&mut self, area: Rect, event: TerminalEvent) -> AppEventResult {
        match event {
            TerminalEvent::Key(key) if key.kind == KeyEventKind::Press => {
                if matches!(
                    key.code,
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q')
                ) || (matches!(key.code, KeyCode::Char('c'))
                    && key.modifiers.contains(KeyModifiers::CONTROL))
                {
                    self.request_quit();
                    return AppEventResult::Quit;
                }
                self.tooltip.hide();
                let mut ignored_bus = EventBus::new();
                let _ = self.handle_event(area, UiRawEvent::KeyPress(key), &mut ignored_bus);
                if self.should_quit {
                    AppEventResult::Quit
                } else {
                    AppEventResult::Continue
                }
            }
            TerminalEvent::Mouse(mouse) => {
                let ui_event = match mouse.kind {
                    MouseEventKind::Moved => Some(UiRawEvent::MouseMove {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    MouseEventKind::Down(MouseButton::Left) => Some(UiRawEvent::MouseDown {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    MouseEventKind::Down(MouseButton::Right) => Some(UiRawEvent::MouseDownRight {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    MouseEventKind::Drag(MouseButton::Left) => Some(UiRawEvent::MouseDrag {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    MouseEventKind::Up(MouseButton::Left) => Some(UiRawEvent::MouseUp {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    MouseEventKind::ScrollUp => Some(UiRawEvent::ScrollUp {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    MouseEventKind::ScrollDown => Some(UiRawEvent::ScrollDown {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    MouseEventKind::ScrollLeft => Some(UiRawEvent::ScrollLeft {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    MouseEventKind::ScrollRight => Some(UiRawEvent::ScrollRight {
                        column: mouse.column,
                        row: mouse.row,
                    }),
                    _ => None,
                };

                if let Some(ui_event) = ui_event {
                    let is_mouse_move = matches!(ui_event, UiRawEvent::MouseMove { .. });
                    let tooltip_changed = match ui_event {
                        UiRawEvent::MouseMove { column, row } => {
                            self.refresh_tooltip_hover(area, column, row)
                        }
                        UiRawEvent::MouseDown { column, row } => {
                            self.tooltip.hide();
                            if self.toast_manager.handle_click(column, row) {
                                // Click consumed by a toast close button.
                                if self.should_quit {
                                    return AppEventResult::Quit;
                                }
                                return AppEventResult::Continue;
                            }
                            self.repeat_candidate = Some((column, row));
                            self.scroll_repeat = None;
                            self.event_bus.publish(UiAction::SystemHitTest {
                                id: SystemId::tag("system.hittest"),
                                column,
                                row,
                            });
                            true
                        }
                        UiRawEvent::MouseDownRight { column, row } => {
                            self.tooltip.hide();
                            self.repeat_candidate = None;
                            self.scroll_repeat = None;
                            self.event_bus.publish(UiAction::SystemHitTest {
                                id: SystemId::tag("system.hittest"),
                                column,
                                row,
                            });
                            true
                        }
                        UiRawEvent::MouseDrag { column, row } => {
                            self.tooltip.hide();
                            if self
                                .scroll_repeat
                                .is_some_and(|repeat| repeat.column == column && repeat.row == row)
                            {
                                self.repeat_candidate = None;
                            } else {
                                self.repeat_candidate = None;
                                self.scroll_repeat = None;
                            }
                            true
                        }
                        UiRawEvent::MouseUp { .. }
                        | UiRawEvent::ScrollUp { .. }
                        | UiRawEvent::ScrollDown { .. }
                        | UiRawEvent::ScrollLeft { .. }
                        | UiRawEvent::ScrollRight { .. } => {
                            self.tooltip.hide();
                            self.repeat_candidate = None;
                            self.scroll_repeat = None;
                            true
                        }
                        _ => false,
                    };
                    let mut ignored_bus = EventBus::new();
                    let result = self.handle_event(area, ui_event, &mut ignored_bus);
                    self.repeat_candidate = None;

                    if self.should_quit {
                        return AppEventResult::Quit;
                    }
                    // For mouse-move, skip the redraw if nothing visually changed.
                    if is_mouse_move && !result.is_dirty() && !tooltip_changed {
                        return AppEventResult::NoRedraw;
                    }
                }

                if self.should_quit {
                    AppEventResult::Quit
                } else {
                    AppEventResult::Continue
                }
            }
            _ => {
                if self.should_quit {
                    AppEventResult::Quit
                } else {
                    AppEventResult::Continue
                }
            }
        }
    }

    fn dispatch_actions(&mut self) {
        let actions = self.event_bus.drain();
        if actions.is_empty() {
            if self.repeat_candidate.is_some() {
                self.scroll_repeat = None;
            }
            return;
        }

        if let Some((column, row)) = self.repeat_candidate {
            self.scroll_repeat = if actions.iter().any(is_line_scroll_action) {
                Some(ScrollArrowRepeat {
                    column,
                    row,
                    next_at: Instant::now() + Duration::from_millis(350),
                })
            } else {
                None
            };
        }

        let mut handlers = std::mem::take(&mut self.action_handlers);
        for action in &actions {
            // Maintain overlay stack.
            if let UiAction::OverlayChanged { id, rect } = action {
                let sys_id: crate::system::Id = id.clone().into();
                self.overlay_stack.retain(|(eid, _)| eid != &sys_id);
                if let Some(r) = rect {
                    self.overlay_stack.push((sys_id, *r));
                }
            }
            // Handle toast requests.
            if let UiAction::ToastRequested {
                kind,
                message,
                duration_ms,
                ..
            } = action
            {
                let theme = self.theme_binding.resolve(&Theme::default());
                self.toast_manager
                    .push(*kind, message.clone(), *duration_ms, &theme);
            }
            self.child.handle_action(action);
            for handler in &mut handlers {
                handler(self, action);
            }
        }
        self.action_handlers = handlers;
    }

    /// Returns `true` if an active (visible) tooltip was cleared — caller should redraw.
    fn refresh_tooltip_hover(&mut self, area: Rect, column: u16, row: u16) -> bool {
        let in_rect =
            |r: Rect| column >= r.x && column < r.x + r.width && row >= r.y && row < r.y + r.height;
        let over_overlay = self.overlay_stack.iter().any(|(_, r)| in_rect(*r));
        let over_toast = self.toast_manager.overlay_rects().any(in_rect);
        let target = if over_overlay || over_toast {
            None
        } else {
            self.child
                .as_any()
                .downcast_ref::<Pane<Id>>()
                .and_then(|pane| pane.tooltip_at(self.content_area(area), column, row))
        };
        self.tooltip.update_hover(target, Instant::now())
    }

    pub(crate) fn handle_idle(&mut self, area: Rect) {
        let now = Instant::now();
        self.toast_manager.tick(now);
        self.handle_scroll_repeat(area);
        let mut idle = std::mem::take(&mut self.idle_handlers);
        for h in &mut idle {
            h(self);
        }
        self.idle_handlers = idle;
        let Some(target) = self.tooltip.tick(now, &self.theme()) else {
            return;
        };
        self.event_bus.publish(UiAction::TooltipRequested {
            id: target.id.clone().into(),
            text: target.text.clone(),
            area: target.area,
            item_id: target.item_id.clone(),
            row: target.row,
            column: target.column,
        });
        self.dispatch_actions();
        if !self.tooltip.is_showing() {
            self.tooltip.show(target.id, target.text, target.area);
        }
        let _ = area;
    }

    fn handle_scroll_repeat(&mut self, area: Rect) {
        let Some(repeat) = self.scroll_repeat else {
            return;
        };
        let now = Instant::now();
        if now < repeat.next_at {
            return;
        }
        self.repeat_candidate = Some((repeat.column, repeat.row));
        let mut ignored_bus = EventBus::new();
        let _ = self.handle_event(
            area,
            UiRawEvent::MouseDown {
                column: repeat.column,
                row: repeat.row,
            },
            &mut ignored_bus,
        );
        if let Some(active_repeat) = self.scroll_repeat.as_mut() {
            active_repeat.next_at = now + Duration::from_millis(60);
        }
        self.repeat_candidate = None;
    }
}

fn is_line_scroll_action(action: &UiAction) -> bool {
    matches!(
        action,
        UiAction::ScrollUp { .. }
            | UiAction::ScrollDown { .. }
            | UiAction::ScrollLeft { .. }
            | UiAction::ScrollRight { .. }
    )
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> Identified<Id>
    for AppRoot<Id, C>
{
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> Themed
    for AppRoot<Id, C>
{
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.theme_binding.set_merged_theme(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> Focusable
    for AppRoot<Id, C>
{
    fn set_focused(&mut self, focused: bool) {
        self.child.set_focused(focused);
    }

    fn can_focus(&self) -> bool {
        self.child.can_focus()
    }

    fn focus_first(&mut self) {
        self.child.focus_first();
    }

    fn focus_last(&mut self) {
        self.child.focus_last();
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> HandleEvent
    for AppRoot<Id, C>
{
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, _bus: &mut EventBus) -> EventResult {
        let _logger_guard = push_ui_logger(self.logger.clone());
        let result = {
            let child_result =
                self.child
                    .handle_event(self.content_area(area), event, &mut self.event_bus);
            if child_result != EventResult::Bubble {
                child_result
            } else {
                match event {
                    UiRawEvent::KeyPress(key)
                        if matches!(key.code, KeyCode::BackTab)
                            || (matches!(key.code, KeyCode::Tab)
                                && key
                                    .modifiers
                                    .contains(crossterm::event::KeyModifiers::SHIFT)) =>
                    {
                        self.child.focus_last();
                        EventResult::Handled
                    }
                    UiRawEvent::KeyPress(key) if matches!(key.code, KeyCode::Tab) => {
                        self.child.focus_first();
                        EventResult::Handled
                    }
                    _ => EventResult::Bubble,
                }
            }
        };
        for action in self.child.drain_actions() {
            self.event_bus.publish(action);
        }
        if result.is_consumed() {
            self.dispatch_actions();
        }
        result
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> Render
    for AppRoot<Id, C>
{
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let _logger_guard = push_ui_logger(self.logger.clone());
        if area.width == 0 || area.height == 0 {
            return;
        }

        let theme = self.theme_binding.resolve(&ctx.theme);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        frame.render_widget(
            Block::default().style(Style::default().fg(normal.fg).bg(normal.bg)),
            area,
        );

        if let Some(title) = &self.title {
            let title_area = Rect::new(area.x, area.y, area.width, 1);
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled(
                    title.clone(),
                    Style::default().fg(normal.fg).bg(normal.bg),
                )))
                .alignment(Alignment::Left),
                title_area,
            );
        }

        self.child.render_with_context(
            frame,
            self.content_area(area),
            &ComponentContext::new(theme.clone()).with_logger_handle(self.logger.clone()),
        );
        if !self.toast_manager.is_empty() {
            self.toast_manager.render(area, frame.buffer_mut(), &theme);
        }
        if let Some(active) = self.tooltip.active() {
            render_tooltip(area, frame.buffer_mut(), &theme, active);
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static, C: Widget> Component
    for AppRoot<Id, C>
{
    fn size_hint(&self) -> crate::traits::SizeHint {
        let child = self.child.size_hint().preferred;
        crate::traits::SizeHint::fixed(ComponentSize::new(
            child.width,
            child.height.saturating_add(u16::from(self.title.is_some())),
        ))
    }
}
