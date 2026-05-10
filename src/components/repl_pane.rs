use std::hash::Hash;

use crossterm::event::{KeyCode, KeyModifiers};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::Paragraph;

use crate::components::border::{BorderStyle, BorderType};
use crate::components::input::Input;
use crate::system::{EventBus, Id as CoreId};
use crate::themes::{THEME_NORMAL, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, SizeHint, ThemeBinding, Themed, UiAction, UiRawEvent,
    WidgetNode,
};

pub enum ReplEntry<Id: Clone + Eq + Hash + Into<CoreId> + 'static> {
    /// A read-only text line.
    Text(String),
    /// A frozen submitted command (dim/muted style, includes `"> "` prefix).
    Label { id: Id, text: String },
    /// An active input prompt.
    Input { id: Id, widget: Input<Id> },
    /// An output widget (e.g. a TableView) with a fixed row height.
    Output {
        id: Id,
        widget: Box<dyn WidgetNode<Id>>,
        height: u16,
    },
}

pub struct ReplPane<Id: Clone + Eq + Hash + Into<CoreId> + 'static> {
    id: Id,
    entries: Vec<ReplEntry<Id>>,
    /// Number of rows scrolled past at the top.
    scroll_offset: usize,
    /// Total logical row count across all entries.
    total_rows: usize,
    theme_binding: ThemeBinding,
    /// Last applied theme so new entries can be themed on creation.
    current_theme: Option<Theme>,
    /// Index of the currently focused entry (Input or Output).
    focused_idx: Option<usize>,
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> ReplPane<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            entries: Vec::new(),
            scroll_offset: 0,
            total_rows: 0,
            theme_binding: ThemeBinding::default(),
            current_theme: None,
            focused_idx: None,
        }
    }

    /// Appends a read-only text line.
    pub fn push_text(&mut self, line: impl Into<String>) {
        self.entries.push(ReplEntry::Text(line.into()));
        self.total_rows += 1;
    }

    /// Appends a frozen label (e.g. a previously submitted command).
    pub fn push_label(&mut self, id: Id, text: impl Into<String>) {
        self.entries.push(ReplEntry::Label {
            id,
            text: text.into(),
        });
        self.total_rows += 1;
    }

    /// Appends an active input prompt and focuses it.
    pub fn push_input(&mut self, id: Id) {
        let new_idx = self.entries.len();

        // Unfocus the previously focused entry.
        if let Some(old) = self.focused_idx {
            if old < self.entries.len() {
                self.set_entry_focused(old, false);
            }
        }
        self.focused_idx = Some(new_idx);

        let mut widget = Input::new(id.clone())
            .with_placeholder("Enter command...")
            // Use with_border_type so border_type_override=true, preventing the
            // theme from overriding None back to Rounded at render time.
            .with_border(BorderStyle::new().with_border_type(BorderType::None));
        if let Some(theme) = &self.current_theme {
            widget.apply_theme(theme.clone());
        }
        widget.set_focused(true);

        self.entries.push(ReplEntry::Input { id, widget });
        self.total_rows += 1;
    }

    /// Appends an output widget (e.g. a TableView) with a given logical row height.
    pub fn push_output(&mut self, id: Id, widget: Box<dyn WidgetNode<Id>>, height: u16) {
        self.total_rows += height as usize;
        self.entries.push(ReplEntry::Output { id, widget, height });
    }

    /// Replaces the last `ReplEntry::Input` with a `ReplEntry::Label` containing
    /// its submitted text (with `"> "` prefix).  Row count is unchanged.
    pub fn freeze_last_input(&mut self) {
        let last_idx = self
            .entries
            .iter()
            .rposition(|e| matches!(e, ReplEntry::Input { .. }));
        if let Some(idx) = last_idx {
            if let ReplEntry::Input { id, widget } = &self.entries[idx] {
                let text = match widget.value() {
                    ComponentValue::Text(t) => t,
                    _ => String::new(),
                };
                let label_text = format!("> {text}");
                let id = id.clone();
                self.entries[idx] = ReplEntry::Label {
                    id,
                    text: label_text,
                };
                // focused_idx now points to a Label — push_input will update it.
            }
        }
    }

    // -------------------------------------------------------------------------
    // Focus helpers
    // -------------------------------------------------------------------------

    fn focusable_indices(&self) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, ReplEntry::Input { .. } | ReplEntry::Output { .. }))
            .map(|(i, _)| i)
            .collect()
    }

    fn set_entry_focused(&mut self, idx: usize, focused: bool) {
        match &mut self.entries[idx] {
            ReplEntry::Input { widget, .. } => widget.set_focused(focused),
            ReplEntry::Output { widget, .. } => widget.set_focused(focused),
            _ => {}
        }
    }

    fn focus_entry(&mut self, idx: Option<usize>) {
        if let Some(old) = self.focused_idx {
            if old < self.entries.len() {
                self.set_entry_focused(old, false);
            }
        }
        self.focused_idx = idx;
        if let Some(new) = idx {
            if new < self.entries.len() {
                self.set_entry_focused(new, true);
            }
        }
    }

    fn cycle_focus_forward(&mut self) {
        let focusables = self.focusable_indices();
        if focusables.is_empty() {
            return;
        }
        let next = self
            .focused_idx
            .and_then(|cur| focusables.iter().position(|&i| i == cur))
            .map(|pos| focusables[(pos + 1) % focusables.len()])
            .unwrap_or(focusables[0]);
        self.focus_entry(Some(next));
    }

    fn cycle_focus_backward(&mut self) {
        let focusables = self.focusable_indices();
        if focusables.is_empty() {
            return;
        }
        let last = focusables.len() - 1;
        let prev = self
            .focused_idx
            .and_then(|cur| focusables.iter().position(|&i| i == cur))
            .map(|pos| {
                if pos == 0 {
                    focusables[last]
                } else {
                    focusables[pos - 1]
                }
            })
            .unwrap_or(focusables[last]);
        self.focus_entry(Some(prev));
    }

    // -------------------------------------------------------------------------
    // Layout helpers
    // -------------------------------------------------------------------------

    fn entry_row_height(entry: &ReplEntry<Id>) -> usize {
        match entry {
            ReplEntry::Text(_) | ReplEntry::Label { .. } | ReplEntry::Input { .. } => 1,
            ReplEntry::Output { height, .. } => *height as usize,
        }
    }

    fn max_scroll_offset(&self, viewport_height: usize) -> usize {
        self.total_rows.saturating_sub(viewport_height)
    }

    /// Computes visible entry rects for the given viewport area.
    fn layout_entries(&self, area: Rect) -> Vec<(usize, Rect)> {
        let mut result = Vec::new();
        let mut cum_rows: usize = 0;
        let mut screen_y = area.y;
        let area_bottom = area.y.saturating_add(area.height);

        for (i, entry) in self.entries.iter().enumerate() {
            let h = Self::entry_row_height(entry);
            let entry_start = cum_rows;
            let entry_end = cum_rows + h;
            cum_rows += h;

            if entry_end <= self.scroll_offset {
                continue;
            }
            if screen_y >= area_bottom {
                break;
            }

            let clip_top = if entry_start < self.scroll_offset {
                self.scroll_offset - entry_start
            } else {
                0
            };

            let remaining = (area_bottom - screen_y) as usize;
            let visible_h = (h - clip_top).min(remaining);
            if visible_h == 0 {
                continue;
            }

            result.push((
                i,
                Rect {
                    x: area.x,
                    y: screen_y,
                    width: area.width,
                    height: visible_h as u16,
                },
            ));

            screen_y = screen_y.saturating_add(visible_h as u16);
        }

        result
    }

    /// Returns the widget-render rect for an entry given its layout rect.
    /// Input: strips the 2-char `"> "` prefix.
    /// Output: clamps width to preferred width if set.
    fn widget_rect(&self, idx: usize, layout_rect: Rect) -> Rect {
        match &self.entries[idx] {
            ReplEntry::Input { .. } => {
                if layout_rect.width > 2 {
                    Rect {
                        x: layout_rect.x + 2,
                        width: layout_rect.width - 2,
                        ..layout_rect
                    }
                } else {
                    layout_rect
                }
            }
            ReplEntry::Output { widget, .. } => {
                let pw = widget.size_hint().preferred.width;
                if pw > 0 {
                    Rect {
                        width: layout_rect.width.min(pw),
                        ..layout_rect
                    }
                } else {
                    layout_rect
                }
            }
            _ => layout_rect,
        }
    }

    /// Routes an event to the widget inside the entry at `idx`.
    fn dispatch_to(
        &mut self,
        idx: usize,
        rect: Rect,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        match &mut self.entries[idx] {
            ReplEntry::Input { widget, .. } => widget.handle_event(rect, event, bus),
            ReplEntry::Output { widget, .. } => widget.handle_event(rect, event, bus),
            _ => EventResult::Bubble,
        }
    }
}

// -----------------------------------------------------------------------------
// Trait implementations
// -----------------------------------------------------------------------------

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Identified<Id> for ReplPane<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Themed for ReplPane<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.theme_binding.set_merged_theme(theme.clone());
        }
        self.current_theme = Some(theme.clone());
        for entry in &mut self.entries {
            match entry {
                ReplEntry::Input { widget, .. } => widget.apply_theme(theme.clone()),
                ReplEntry::Output { widget, .. } => widget.apply_theme(theme.clone()),
                _ => {}
            }
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Focusable for ReplPane<Id> {
    fn set_focused(&mut self, focused: bool) {
        if focused {
            if self.focused_idx.is_none() {
                self.focused_idx = self
                    .entries
                    .iter()
                    .rposition(|e| matches!(e, ReplEntry::Input { .. }));
            }
            if let Some(idx) = self.focused_idx {
                if idx < self.entries.len() {
                    self.set_entry_focused(idx, true);
                }
            }
        } else if let Some(idx) = self.focused_idx {
            if idx < self.entries.len() {
                self.set_entry_focused(idx, false);
            }
        }
    }

    fn can_focus(&self) -> bool {
        true
    }

    fn focus_first(&mut self) {
        let focusables = self.focusable_indices();
        if let Some(&first) = focusables.first() {
            self.focus_entry(Some(first));
        }
    }

    fn focus_last(&mut self) {
        let focusables = self.focusable_indices();
        if let Some(&last) = focusables.last() {
            self.focus_entry(Some(last));
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> HandleEvent for ReplPane<Id> {
    fn handle_action(&mut self, action: &crate::traits::UiAction) {
        for entry in &mut self.entries {
            if let ReplEntry::Output { widget, .. } = entry {
                widget.handle_action(action);
            }
        }
    }

    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        match event {
            // ------------------------------------------------------------------
            // Tab / Shift-Tab: cycle focus within the pane.
            // ------------------------------------------------------------------
            UiRawEvent::KeyPress(key)
                if key.code == KeyCode::Tab && !key.modifiers.contains(KeyModifiers::SHIFT) =>
            {
                self.cycle_focus_forward();
                return EventResult::Handled;
            }
            UiRawEvent::KeyPress(key)
                if key.code == KeyCode::BackTab
                    || (key.code == KeyCode::Tab
                        && key.modifiers.contains(KeyModifiers::SHIFT)) =>
            {
                self.cycle_focus_backward();
                return EventResult::Handled;
            }

            // ------------------------------------------------------------------
            // Mouse events: route to the entry under the cursor.
            // ------------------------------------------------------------------
            UiRawEvent::MouseDown { column, row }
            | UiRawEvent::MouseDownRight { column, row }
            | UiRawEvent::MouseDrag { column, row }
            | UiRawEvent::MouseUp { column, row }
            | UiRawEvent::MouseMove { column, row } => {
                let layout = self.layout_entries(area);
                let found = layout.into_iter().find(|(_, r)| in_rect(column, row, *r));
                if let Some((idx, layout_rect)) = found {
                    if matches!(
                        event,
                        UiRawEvent::MouseDown { .. } | UiRawEvent::MouseDownRight { .. }
                    ) {
                        self.focus_entry(Some(idx));
                    }
                    let wr = self.widget_rect(idx, layout_rect);
                    return self.dispatch_to(idx, wr, event, bus);
                }
                return EventResult::Bubble;
            }

            // ------------------------------------------------------------------
            // Scroll events: route to an Output entry under the mouse, else
            // scroll the pane.
            // ------------------------------------------------------------------
            UiRawEvent::ScrollUp { column, row } | UiRawEvent::ScrollDown { column, row } => {
                let layout = self.layout_entries(area);
                let found = layout.into_iter().find(|(_, r)| in_rect(column, row, *r));
                if let Some((idx, layout_rect)) = found {
                    if matches!(self.entries[idx], ReplEntry::Output { .. }) {
                        let wr = self.widget_rect(idx, layout_rect);
                        return self.dispatch_to(idx, wr, event, bus);
                    }
                }
                // No Output under mouse — scroll the pane.
                match event {
                    UiRawEvent::ScrollUp { .. } => {
                        self.scroll_offset = self.scroll_offset.saturating_sub(3);
                    }
                    UiRawEvent::ScrollDown { .. } => {
                        let max = self.max_scroll_offset(area.height as usize);
                        self.scroll_offset = (self.scroll_offset + 3).min(max);
                    }
                    _ => {}
                }
                return EventResult::Handled;
            }

            // ------------------------------------------------------------------
            // Keyboard events.
            // ------------------------------------------------------------------
            UiRawEvent::KeyPress(key) => {
                // 1. If an Output entry is focused, give it first crack at all keys.
                if let Some(fidx) = self.focused_idx {
                    if matches!(self.entries.get(fidx), Some(ReplEntry::Output { .. })) {
                        let layout = self.layout_entries(area);
                        let found = layout.into_iter().find(|(i, _)| *i == fidx);
                        if let Some((_, layout_rect)) = found {
                            let wr = self.widget_rect(fidx, layout_rect);
                            let result = self.dispatch_to(fidx, wr, event, bus);
                            if result != EventResult::Bubble {
                                return result;
                            }
                        }
                    }
                }

                // 2. Pane-level scroll keys (arrow / page).
                match key.code {
                    KeyCode::Up => {
                        self.scroll_offset = self.scroll_offset.saturating_sub(1);
                        return EventResult::Handled;
                    }
                    KeyCode::Down => {
                        let max = self.max_scroll_offset(area.height as usize);
                        self.scroll_offset = (self.scroll_offset + 1).min(max);
                        return EventResult::Handled;
                    }
                    KeyCode::PageUp => {
                        self.scroll_offset =
                            self.scroll_offset.saturating_sub(area.height as usize);
                        return EventResult::Handled;
                    }
                    KeyCode::PageDown => {
                        let max = self.max_scroll_offset(area.height as usize);
                        self.scroll_offset = (self.scroll_offset + area.height as usize).min(max);
                        return EventResult::Handled;
                    }
                    _ => {}
                }

                // 3. Route remaining keys to the last Input entry.
                let last_input_idx = self
                    .entries
                    .iter()
                    .rposition(|e| matches!(e, ReplEntry::Input { .. }));
                let Some(idx) = last_input_idx else {
                    return EventResult::Bubble;
                };

                let layout = self.layout_entries(area);
                let layout_rect = layout
                    .into_iter()
                    .find(|(i, _)| *i == idx)
                    .map(|(_, r)| r)
                    .unwrap_or(Rect {
                        x: area.x,
                        y: area.bottom().saturating_sub(1),
                        width: area.width,
                        height: 1,
                    });
                let wr = self.widget_rect(idx, layout_rect);

                let input_id;
                let result;
                if let ReplEntry::Input { id, widget } = &mut self.entries[idx] {
                    input_id = id.clone();
                    result = widget.handle_event(wr, event, bus);
                } else {
                    return EventResult::Bubble;
                }

                // Intercept Enter bubbling from Input.
                if result == EventResult::Bubble && key.code == KeyCode::Enter {
                    if let ReplEntry::Input { widget, .. } = &self.entries[idx] {
                        if let ComponentValue::Text(text) = widget.value() {
                            if !text.is_empty() {
                                bus.publish(UiAction::InputSubmitted {
                                    id: input_id.into(),
                                    text,
                                });
                            }
                        }
                    }
                    return EventResult::Handled;
                }

                return result;
            }

            _ => {}
        }

        EventResult::Bubble
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Render for ReplPane<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let theme = self.theme_binding.resolve(&ctx.theme);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let normal_style = Style::default().fg(normal.fg).bg(normal.bg);
        let label_style = Style::default()
            .fg(Color::DarkGray)
            .bg(normal.bg)
            .add_modifier(Modifier::DIM);
        let child_ctx = ctx.clone().with_theme(theme);

        for (idx, rect) in self.layout_entries(area) {
            match &self.entries[idx] {
                ReplEntry::Text(text) => {
                    frame.render_widget(Paragraph::new(text.as_str()).style(normal_style), rect);
                }
                ReplEntry::Label { text, .. } => {
                    frame.render_widget(Paragraph::new(text.as_str()).style(label_style), rect);
                }
                ReplEntry::Input { widget, .. } => {
                    if rect.width > 2 {
                        let prefix_rect = Rect {
                            x: rect.x,
                            y: rect.y,
                            width: 2,
                            height: 1,
                        };
                        frame.render_widget(
                            Paragraph::new(Span::styled("> ", normal_style)),
                            prefix_rect,
                        );
                        let input_rect = Rect {
                            x: rect.x + 2,
                            y: rect.y,
                            width: rect.width - 2,
                            height: rect.height,
                        };
                        widget.render_with_context(frame, input_rect, &child_ctx);
                    }
                }
                ReplEntry::Output { widget, .. } => {
                    let pw = widget.size_hint().preferred.width;
                    let render_rect = if pw > 0 {
                        Rect {
                            width: rect.width.min(pw),
                            ..rect
                        }
                    } else {
                        rect
                    };
                    widget.render_with_context(frame, render_rect, &child_ctx);
                }
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Component for ReplPane<Id> {
    fn size_hint(&self) -> SizeHint {
        SizeHint::new(ComponentSize::new(0, 0), ComponentSize::new(0, 0), None)
    }
}

// -----------------------------------------------------------------------------
// Utilities
// -----------------------------------------------------------------------------

fn in_rect(column: u16, row: u16, rect: Rect) -> bool {
    column >= rect.x
        && column < rect.x.saturating_add(rect.width)
        && row >= rect.y
        && row < rect.y.saturating_add(rect.height)
}
