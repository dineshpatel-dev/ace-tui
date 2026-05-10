use ratatui::Frame;
use ratatui::layout::Rect;

use crate::system::{EventBus, Id as CoreId};
use crate::themes::Theme;
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeConstraint, SizeHint, ThemeBinding, Themed, UiAction, UiRawEvent, Widget,
};

struct StackEntry {
    id: CoreId,
    widget: Box<dyn Widget>,
}

pub struct StackedPane {
    pub id: CoreId,
    panes: Vec<StackEntry>,
    active_index: Option<usize>,
    focused: bool,
    size_constraint: SizeConstraint,
    theme_binding: ThemeBinding,
}

impl StackedPane {
    pub fn new(id: CoreId) -> Self {
        Self {
            id,
            panes: Vec::new(),
            active_index: None,
            focused: false,
            size_constraint: SizeConstraint::default(),
            theme_binding: ThemeBinding::default(),
        }
    }

    pub fn push(&mut self, id: CoreId, widget: Box<dyn Widget>) {
        self.panes.push(StackEntry { id, widget });
        if self.active_index.is_none() {
            self.active_index = Some(0);
        }
    }

    pub fn remove(&mut self, id: &CoreId) {
        let Some(pos) = self.panes.iter().position(|e| &e.id == id) else {
            return;
        };
        self.panes.remove(pos);
        match self.active_index {
            Some(i) if i >= self.panes.len() && !self.panes.is_empty() => {
                self.active_index = Some(self.panes.len() - 1);
            }
            Some(_) if self.panes.is_empty() => {
                self.active_index = None;
            }
            _ => {}
        }
    }

    pub fn set_active_by_id(&mut self, id: &CoreId) -> bool {
        if let Some(pos) = self.panes.iter().position(|e| &e.id == id) {
            self.active_index = Some(pos);
            true
        } else {
            false
        }
    }

    pub fn active_id(&self) -> Option<&CoreId> {
        self.active_index
            .and_then(|i| self.panes.get(i))
            .map(|e| &e.id)
    }

    fn active_widget_mut(&mut self) -> Option<&mut Box<dyn Widget>> {
        self.active_index
            .and_then(|i| self.panes.get_mut(i))
            .map(|e| &mut e.widget)
    }

    fn active_widget(&self) -> Option<&Box<dyn Widget>> {
        self.active_index
            .and_then(|i| self.panes.get(i))
            .map(|e| &e.widget)
    }
}

impl Identified<CoreId> for StackedPane {
    fn id(&self) -> &CoreId {
        &self.id
    }
}

impl Themed for StackedPane {
    fn apply_theme(&mut self, theme: Theme) {
        self.theme_binding.set_merged_theme(theme.clone());
        for entry in &mut self.panes {
            entry.widget.apply_theme(theme.clone());
        }
    }
}

impl Focusable for StackedPane {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if let Some(w) = self.active_widget_mut() {
            w.set_focused(focused);
        }
    }
    fn focus_first(&mut self) {
        self.focused = true;
        if let Some(w) = self.active_widget_mut() {
            w.focus_first();
        }
    }
    fn focus_last(&mut self) {
        self.focused = true;
        if let Some(w) = self.active_widget_mut() {
            w.focus_last();
        }
    }
}

impl Component for StackedPane {
    fn size_hint(&self) -> SizeHint {
        let mut max_w = 0u16;
        let mut max_h = 0u16;
        for entry in &self.panes {
            let h = entry.widget.size_hint();
            max_w = max_w.max(h.min.width);
            max_h = max_h.max(h.min.height);
        }
        let w = self.size_constraint.width.unwrap_or(max_w);
        let h = self.size_constraint.height.unwrap_or(max_h);
        let size = ComponentSize::new(w.max(1), h.max(1));
        SizeHint {
            min: size,
            preferred: size,
            max: None,
        }
    }
}

impl Render for StackedPane {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        if let Some(widget) = self.active_widget() {
            widget.render_with_context(frame, area, ctx);
        }
    }
}

impl HandleEvent for StackedPane {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        if let Some(w) = self.active_widget_mut() {
            w.handle_event(area, event, bus)
        } else {
            EventResult::Bubble
        }
    }

    fn handle_action(&mut self, action: &UiAction) {
        if let Some(w) = self.active_widget_mut() {
            w.handle_action(action);
        }
    }

    fn drain_actions(&mut self) -> Vec<UiAction> {
        if let Some(w) = self.active_widget_mut() {
            w.drain_actions()
        } else {
            Vec::new()
        }
    }
}
