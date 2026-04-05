use std::cell::Cell;
use std::hash::Hash;

use ratatui::layout::Rect;
use ratatui::Frame;

use crate::system::EventBus;
use crate::themes::Theme;
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeHint, ThemeBinding, Themed, UiAction, UiRawEvent, WidgetNode,
};

/// A pane that slides in from the left with an animated width transition.
///
/// Place content inside via [`SlidePanel::with_content`].
/// Toggle open/closed with [`SlidePanel::set_open`] or [`SlidePanel::toggle`].
/// The animation advances one step per render frame.
pub struct SlidePanel<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    content: Option<Box<dyn WidgetNode<Id>>>,
    open: bool,
    max_width: u16,
    current_width: Cell<u16>,
    step: u16,
    focused: bool,
    theme_binding: ThemeBinding,
}

impl<Id: Clone + Eq + Hash + 'static> SlidePanel<Id> {
    pub fn new(id: Id, max_width: u16) -> Self {
        Self {
            id,
            content: None,
            open: false,
            max_width,
            current_width: Cell::new(0),
            step: 4,
            focused: false,
            theme_binding: ThemeBinding::default(),
        }
    }

    /// Set the content widget displayed inside the panel.
    pub fn with_content<W: WidgetNode<Id> + 'static>(mut self, content: W) -> Self {
        self.content = Some(Box::new(content));
        self
    }

    /// Override the animation step (columns per frame). Default is 4.
    pub fn with_step(mut self, step: u16) -> Self {
        self.step = step;
        self
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_animating(&self) -> bool {
        let target = if self.open { self.max_width } else { 0 };
        self.current_width.get() != target
    }

    fn advance_animation(&self) {
        let target = if self.open { self.max_width } else { 0 };
        let cur = self.current_width.get();
        if cur == target {
            return;
        }
        let next = if cur < target {
            (cur + self.step).min(target)
        } else {
            cur.saturating_sub(self.step).max(target)
        };
        self.current_width.set(next);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for SlidePanel<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for SlidePanel<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let w = self.current_width.get().min(area.width);
        if w == 0 || area.height == 0 {
            return;
        }
        let render_area = Rect::new(area.x, area.y, w, area.height);
        if let Some(content) = &self.content {
            content.render_with_context(frame, render_area, ctx);
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for SlidePanel<Id> {
    fn size_hint(&self) -> SizeHint {
        self.advance_animation();
        let w = self.current_width.get();
        SizeHint {
            min: ComponentSize::new(0, 1),
            preferred: ComponentSize::new(w, 1),
            max: None,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for SlidePanel<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if self.current_width.get() > 0 {
            if let Some(c) = &mut self.content {
                c.set_focused(focused);
            }
        }
    }

    fn focus_first(&mut self) {
        self.focused = true;
        if self.current_width.get() > 0 {
            if let Some(c) = &mut self.content {
                c.focus_first();
            }
        }
    }

    fn focus_last(&mut self) {
        self.focused = true;
        if self.current_width.get() > 0 {
            if let Some(c) = &mut self.content {
                c.focus_last();
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> HandleEvent for SlidePanel<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        if self.current_width.get() == 0 {
            return EventResult::Bubble;
        }
        if let Some(content) = &mut self.content {
            let w = self.current_width.get().min(area.width);
            let visible_area = Rect::new(area.x, area.y, w, area.height);
            content.handle_event(visible_area, event, bus)
        } else {
            EventResult::Bubble
        }
    }

    fn handle_action(&mut self, action: &UiAction) {
        if let Some(content) = &mut self.content {
            content.handle_action(action);
        }
    }

    fn drain_actions(&mut self) -> Vec<UiAction> {
        if let Some(content) = &mut self.content {
            content.drain_actions()
        } else {
            Vec::new()
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for SlidePanel<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        self.theme_binding.set_merged_theme(theme.clone());
        if let Some(c) = &mut self.content {
            c.apply_theme(theme);
        }
    }
}
