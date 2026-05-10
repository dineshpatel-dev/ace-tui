use std::cell::RefCell;
use std::hash::Hash;
use std::rc::Rc;

use crossterm::event::KeyCode;
use ratatui::Frame;
use ratatui::style::Color as TuiColor;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::components::border::{BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::components::padding::{Padding, inset_rect};
use crate::components::scroll_pane::{
    ScrollActionKind, ScrollArrowHit, ScrollDragState, ScrollPaneState, ScrollTrackHit,
    build_scroll_action, compute_scrollbar_rects, drag_scroll_to_offset, draw_scroll_pane,
    scroll_action_offset, scroll_arrow_hit, scroll_corner_hit, scroll_track_hit, start_scroll_drag,
};
use crate::system::{EventBus, Id as CoreId, TooltipTarget};
use crate::text::screen_width;
use crate::themes::{THEME_BORDER, THEME_BORDER_FOCUS, THEME_NORMAL, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, ComponentVisuals, EventResult,
    Focusable, GetValue, HandleEvent, Identified, Render, SetValue, SizeConstraint, SizeHint,
    ThemeBinding, Themed, UiAction, UiRawEvent,
};

type TreeLoader = Rc<dyn Fn(&str) -> Vec<TreeNode>>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreeNode {
    pub id: String,
    pub label: String,
    pub children: Vec<TreeNode>,
    pub expanded: bool,
    pub lazy: bool,
    pub loaded: bool,
}

impl TreeNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
            expanded: false,
            lazy: false,
            loaded: true,
        }
    }

    pub fn with_children(mut self, children: Vec<TreeNode>) -> Self {
        self.children = children;
        self.loaded = true;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn lazy(mut self) -> Self {
        self.lazy = true;
        self.loaded = false;
        self
    }

    fn can_expand(&self) -> bool {
        self.lazy || !self.children.is_empty()
    }
}

#[derive(Clone, Debug)]
struct FlatTreeRow {
    id: String,
    label: String,
    parent_id: Option<String>,
    guide_prefix: String,
    branch_prefix: String,
    chevron_prefix: String,
    width: usize,
    can_expand: bool,
}

#[derive(Clone)]
pub struct TreeViewState {
    pub nodes: Vec<TreeNode>,
    pub selected: Option<String>,
    pub scroll: usize,
    pub x_scroll: usize,
    pub hovered_row: Option<usize>,
    pub padding: Padding,
}

#[derive(Clone)]
pub struct TreeView<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: TreeViewState,
    visuals: ComponentVisuals,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    scroll_drag: Option<ScrollDragState>,
    theme_binding: ThemeBinding,
    loader: Option<TreeLoader>,
    rendered_row_areas: RefCell<Vec<(usize, ratatui::layout::Rect)>>,
    rendered_chevron_areas: RefCell<Vec<(usize, ratatui::layout::Rect)>>,
}

const VIS_SELECTED_STYLE: &str = "selected_style";
const VIS_HOVERED_STYLE: &str = "hovered_style";
const VIS_TEXT_STYLE: &str = "text_style";
const VIS_GUIDE_STYLE: &str = "guide_style";
const VIS_GLYPH_VERTICAL: &str = "glyph_vertical";
const VIS_GLYPH_BRANCH: &str = "glyph_branch";
const VIS_GLYPH_LAST_BRANCH: &str = "glyph_last_branch";
const VIS_GLYPH_EXPANDED: &str = "glyph_expanded";
const VIS_GLYPH_COLLAPSED: &str = "glyph_collapsed";

impl<Id: Clone + Eq + Hash + 'static> TreeView<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: TreeViewState {
                nodes: Vec::new(),
                selected: None,
                scroll: 0,
                x_scroll: 0,
                hovered_row: None,
                padding: Padding::default(),
            },
            visuals: {
                let mut visuals = ComponentVisuals::default();
                visuals.set_style(
                    VIS_SELECTED_STYLE,
                    Style::default().fg(Color::Black).bg(Color::LightGreen),
                );
                visuals.set_style(VIS_HOVERED_STYLE, Style::default().bg(Color::Indexed(18)));
                visuals.set_style(VIS_TEXT_STYLE, Style::default().fg(Color::White));
                visuals.set_style(VIS_GUIDE_STYLE, Style::default().fg(Color::Gray));
                visuals.set_text(VIS_GLYPH_VERTICAL, "\u{2502}");
                visuals.set_text(VIS_GLYPH_BRANCH, "\u{251C}\u{2500}");
                visuals.set_text(VIS_GLYPH_LAST_BRANCH, "\u{2514}\u{2500}");
                visuals.set_text(VIS_GLYPH_EXPANDED, "\u{25BE}");
                visuals.set_text(VIS_GLYPH_COLLAPSED, "\u{25B8}");
                visuals
            },
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.tree.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            scroll_drag: None,
            theme_binding: ThemeBinding::default(),
            loader: None,
            rendered_row_areas: RefCell::new(Vec::new()),
            rendered_chevron_areas: RefCell::new(Vec::new()),
        }
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme.clone());
        self.apply_theme_to_self(theme);
        self
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.chrome.border_mut().set_title(title);
        self
    }

    pub fn with_nodes(mut self, nodes: Vec<TreeNode>) -> Self {
        self.state.nodes = nodes;
        self.ensure_valid_selection();
        self
    }

    pub fn set_nodes(&mut self, nodes: Vec<TreeNode>) {
        self.state.nodes = nodes;
        self.ensure_valid_selection();
    }

    pub fn set_selected(&mut self, selected: Option<impl Into<String>>) {
        self.state.selected = selected.map(Into::into);
        self.ensure_valid_selection();
    }

    pub fn with_selected(mut self, selected: Option<impl Into<String>>) -> Self {
        self.state.selected = selected.map(Into::into);
        self
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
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

    pub fn with_size(mut self, width: Option<u16>, height: Option<u16>) -> Self {
        self.size_constraint = SizeConstraint::new(width, height);
        self
    }

    pub fn with_loader<F>(mut self, loader: F) -> Self
    where
        F: Fn(&str) -> Vec<TreeNode> + 'static,
    {
        self.loader = Some(Rc::new(loader));
        self
    }

    pub fn selected(&self) -> Option<&str> {
        self.state.selected.as_deref()
    }

    pub fn set_selected_key(&mut self, selected: Option<impl Into<String>>) {
        self.set_selected(selected);
    }

    pub fn with_selected_key(self, selected: Option<impl Into<String>>) -> Self {
        self.with_selected(selected)
    }

    pub fn selected_key(&self) -> Option<&str> {
        self.selected()
    }

    pub fn tooltip_at(
        &self,
        area: ratatui::layout::Rect,
        column: u16,
        row: u16,
    ) -> Option<TooltipTarget<Id>> {
        let row_index = rendered_row_index_from_point(&self.rendered_row_areas, column, row)?;
        let rows = self.flat_rows();
        let row_data = rows.get(row_index)?;
        let row_area = self
            .rendered_row_areas
            .borrow()
            .iter()
            .find(|(idx, _)| *idx == row_index)
            .map(|(_, rect)| *rect)
            .unwrap_or(area);
        Some(TooltipTarget {
            id: self.id.clone(),
            text: row_data.label.clone(),
            area: row_area,
            delay_ms: None,
            item_id: Some(row_data.id.clone()),
            row: Some(row_index),
            column: None,
        })
    }

    fn flat_rows(&self) -> Vec<FlatTreeRow> {
        let mut rows = Vec::new();
        flatten_nodes(
            &self.state.nodes,
            None,
            &mut Vec::new(),
            &self.visuals,
            &mut rows,
        );
        rows
    }

    fn ensure_valid_selection(&mut self) {
        let rows = self.flat_rows();
        if rows.is_empty() {
            self.state.selected = None;
            self.state.scroll = 0;
            return;
        }
        let exists = self
            .state
            .selected
            .as_ref()
            .is_some_and(|selected| rows.iter().any(|row| &row.id == selected));
        if !exists {
            self.state.selected = Some(rows[0].id.clone());
        }
    }

    fn selected_index(&self, rows: &[FlatTreeRow]) -> Option<usize> {
        let selected = self.state.selected.as_ref()?;
        rows.iter().position(|row| &row.id == selected)
    }

    fn max_row_width(&self) -> usize {
        self.flat_rows()
            .iter()
            .map(|row| row.width)
            .max()
            .unwrap_or(0)
    }

    fn emit_selection_action(&self, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        bus.publish(UiAction::TreeSelectionChanged {
            id: self.id.clone().into(),
            selected: self.state.selected.clone(),
        });
    }

    fn emit_toggle_action(&self, bus: &mut EventBus, node_id: &str, expanded: bool)
    where
        Id: Into<CoreId>,
    {
        bus.publish(UiAction::TreeNodeToggled {
            id: self.id.clone().into(),
            node_id: node_id.to_string(),
            expanded,
        });
    }

    fn select_row(
        &mut self,
        index: usize,
        rows: &[FlatTreeRow],
        window_rows: usize,
        bus: &mut EventBus,
    ) where
        Id: Into<CoreId>,
    {
        if let Some(row) = rows.get(index) {
            let changed = self.state.selected.as_deref() != Some(row.id.as_str());
            self.state.selected = Some(row.id.clone());
            if changed {
                self.emit_selection_action(bus);
            }
            self.ensure_visible(index, rows.len(), window_rows);
        }
    }

    fn ensure_visible(&mut self, index: usize, total_rows: usize, window_rows: usize) {
        let window = window_rows.max(1);
        if index < self.state.scroll {
            self.state.scroll = index;
        } else if index >= self.state.scroll.saturating_add(window) {
            self.state.scroll = index.saturating_sub(window.saturating_sub(1));
        }
        let max_scroll = total_rows.saturating_sub(window);
        self.state.scroll = self.state.scroll.min(max_scroll);
    }

    fn move_selection(&mut self, delta: isize, window_rows: usize, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        let rows = self.flat_rows();
        if rows.is_empty() {
            return;
        }
        let current = self.selected_index(&rows).unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, rows.len().saturating_sub(1) as isize) as usize;
        self.select_row(next, &rows, window_rows, bus);
    }

    fn toggle_selected_node(&mut self, expand_if_leaf: bool, bus: &mut EventBus) -> bool
    where
        Id: Into<CoreId>,
    {
        let Some(selected_id) = self.state.selected.clone() else {
            return false;
        };
        if let Some(node) = find_node_mut(&mut self.state.nodes, &selected_id) {
            if !node.can_expand() && !expand_if_leaf {
                return false;
            }
        }
        self.ensure_children_loaded(&selected_id);
        let Some(node) = find_node_mut(&mut self.state.nodes, &selected_id) else {
            return false;
        };
        if !node.can_expand() {
            return false;
        }
        node.expanded = !node.expanded;
        let expanded = node.expanded;
        self.emit_toggle_action(bus, &selected_id, expanded);
        true
    }

    fn expand_selected_node(&mut self, bus: &mut EventBus) -> bool
    where
        Id: Into<CoreId>,
    {
        let Some(selected_id) = self.state.selected.clone() else {
            return false;
        };
        self.ensure_children_loaded(&selected_id);
        let Some(node) = find_node_mut(&mut self.state.nodes, &selected_id) else {
            return false;
        };
        if !node.can_expand() {
            return false;
        }
        if !node.expanded {
            node.expanded = true;
            self.emit_toggle_action(bus, &selected_id, true);
            return true;
        }
        false
    }

    fn collapse_selected_node(&mut self, bus: &mut EventBus) -> bool
    where
        Id: Into<CoreId>,
    {
        let rows = self.flat_rows();
        let Some(selected_index) = self.selected_index(&rows) else {
            return false;
        };
        let selected_id = rows[selected_index].id.clone();
        if let Some(node) = find_node_mut(&mut self.state.nodes, &selected_id)
            && node.expanded
        {
            node.expanded = false;
            self.emit_toggle_action(bus, &selected_id, false);
            return true;
        }
        if let Some(parent_id) = rows[selected_index].parent_id.clone()
            && let Some(parent_index) = rows.iter().position(|row| row.id == parent_id)
        {
            self.select_row(parent_index, &rows, 1, bus);
            return true;
        }
        false
    }

    fn ensure_children_loaded(&mut self, node_id: &str) {
        let Some(loader) = self.loader.as_ref().cloned() else {
            return;
        };
        let Some(node) = find_node_mut(&mut self.state.nodes, node_id) else {
            return;
        };
        if node.lazy && !node.loaded {
            node.children = loader(node_id);
            node.loaded = true;
        }
    }

    fn apply_theme_to_self(&mut self, theme: Theme) {
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_style(Style::default().fg(theme.fgbg_or_default(THEME_BORDER).fg))
                .with_theme(&theme),
        );
        self.chrome.set_focused_border_style(
            Style::default().fg(theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
        );
        self.chrome.set_hovered_border_style(
            Style::default().fg(theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
        );
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        self.visuals
            .set_style(VIS_TEXT_STYLE, Style::default().fg(normal.fg).bg(normal.bg));
        let selected = theme.fgbg_or_default("system.tree.selected");
        self.visuals.set_style(
            VIS_SELECTED_STYLE,
            Style::default().fg(selected.fg).bg(selected.bg),
        );
        let hovered = theme.fgbg_or_default("system.tree.highlighted");
        self.visuals.set_style(
            VIS_HOVERED_STYLE,
            Style::default().fg(hovered.fg).bg(hovered.bg),
        );
        let guide = theme.fgbg_or_default("system.tree.guide");
        self.visuals
            .set_style(VIS_GUIDE_STYLE, Style::default().fg(guide.fg).bg(guide.bg));
        self.visuals.set_text(
            VIS_GLYPH_VERTICAL,
            theme.text_or_default("system.tree.vertical.glyph", "\u{2502}"),
        );
        self.visuals.set_text(
            VIS_GLYPH_BRANCH,
            theme.text_or_default("system.tree.branch.glyph", "\u{251C}\u{2500}"),
        );
        self.visuals.set_text(
            VIS_GLYPH_LAST_BRANCH,
            theme.text_or_default("system.tree.last_branch.glyph", "\u{2514}\u{2500}"),
        );
        self.visuals.set_text(
            VIS_GLYPH_EXPANDED,
            theme.text_or_default("system.tree.expanded.glyph", "\u{25BE}"),
        );
        self.visuals.set_text(
            VIS_GLYPH_COLLAPSED,
            theme.text_or_default("system.tree.collapsed.glyph", "\u{25B8}"),
        );
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for TreeView<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for TreeView<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for TreeView<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> HandleEvent for TreeView<Id> {
    fn handle_event(
        &mut self,
        area: ratatui::layout::Rect,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        let rows = self.flat_rows();
        let window_rows = visible_window_rows(area, &self.state, self.chrome.visual());
        match event {
            UiRawEvent::KeyPress(key) if self.focused => match key.code {
                KeyCode::Up => {
                    self.move_selection(-1, window_rows, bus);
                    EventResult::Handled
                }
                KeyCode::Down => {
                    self.move_selection(1, window_rows, bus);
                    EventResult::Handled
                }
                KeyCode::Left => {
                    if self.collapse_selected_node(bus) {
                        EventResult::Handled
                    } else if self.state.x_scroll > 0 {
                        self.state.x_scroll = self.state.x_scroll.saturating_sub(1);
                        EventResult::Handled
                    } else {
                        EventResult::Bubble
                    }
                }
                KeyCode::Right => {
                    if self.expand_selected_node(bus) {
                        EventResult::Handled
                    } else {
                        self.state.x_scroll = self.state.x_scroll.saturating_add(1);
                        EventResult::Handled
                    }
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    if self.toggle_selected_node(false, bus) {
                        EventResult::Handled
                    } else {
                        EventResult::Bubble
                    }
                }
                KeyCode::Home => {
                    self.select_row(0, &rows, window_rows, bus);
                    EventResult::Handled
                }
                KeyCode::End => {
                    if !rows.is_empty() {
                        self.select_row(rows.len() - 1, &rows, window_rows, bus);
                    }
                    EventResult::Handled
                }
                _ => EventResult::Bubble,
            },
            UiRawEvent::ScrollUp { .. } => {
                self.state.scroll = self.state.scroll.saturating_sub(3);
                EventResult::Handled
            }
            UiRawEvent::ScrollDown { .. } => {
                self.state.scroll = self.state.scroll.saturating_add(3);
                EventResult::Handled
            }
            UiRawEvent::ScrollLeft { .. } => {
                self.state.x_scroll = self.state.x_scroll.saturating_sub(3);
                EventResult::Handled
            }
            UiRawEvent::ScrollRight { .. } => {
                self.state.x_scroll = self.state.x_scroll.saturating_add(3);
                EventResult::Handled
            }
            UiRawEvent::MouseMove { column, row } => {
                self.state.hovered_row =
                    rendered_row_index_from_point(&self.rendered_row_areas, column, row).or_else(
                        || {
                            row_index_from_point(
                                area,
                                &self.state,
                                &self.visuals,
                                self.chrome.visual(),
                                self.max_row_width(),
                                rows.len(),
                                column,
                                row,
                            )
                        },
                    );
                EventResult::Bubble
            }
            UiRawEvent::MouseDown { column, row } => {
                let content = tree_content_area(area, &self.state, self.chrome.visual());
                if content.width > 0 && content.height > 0 {
                    let pane =
                        tree_scroll_pane_state(&self.state, self.max_row_width(), rows.len())
                            .with_window_size(content.height as usize, content.width as usize);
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
                                crate::components::scroll_pane::ScrollThumbHit::Vertical => {
                                    crate::traits::ScrollAxis::Vertical
                                }
                                crate::components::scroll_pane::ScrollThumbHit::Horizontal => {
                                    crate::traits::ScrollAxis::Horizontal
                                }
                            }),
                        ));
                        if let Some(offset) =
                            drag_scroll_to_offset(content, &pane, drag, column, row)
                        {
                            match drag.target {
                                crate::components::scroll_pane::ScrollThumbHit::Vertical => {
                                    let mut next = pane.clone();
                                    next.offset = offset;
                                    bus.publish(build_scroll_action(
                                        &self.id,
                                        &next,
                                        ScrollActionKind::Dragged(
                                            crate::traits::ScrollAxis::Vertical,
                                        ),
                                    ));
                                    self.state.scroll = offset;
                                }
                                crate::components::scroll_pane::ScrollThumbHit::Horizontal => {
                                    let mut next = pane.clone();
                                    next.x_offset = offset;
                                    bus.publish(build_scroll_action(
                                        &self.id,
                                        &next,
                                        ScrollActionKind::Dragged(
                                            crate::traits::ScrollAxis::Horizontal,
                                        ),
                                    ));
                                    self.state.x_scroll = offset;
                                }
                            }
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
                        match hit {
                            ScrollArrowHit::LineUp => {
                                self.state.scroll = self.state.scroll.saturating_sub(1)
                            }
                            ScrollArrowHit::LineDown => {
                                self.state.scroll = self.state.scroll.saturating_add(1)
                            }
                            ScrollArrowHit::ColLeft => {
                                self.state.x_scroll = self.state.x_scroll.saturating_sub(1)
                            }
                            ScrollArrowHit::ColRight => {
                                self.state.x_scroll = self.state.x_scroll.saturating_add(1)
                            }
                        }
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
                        match hit {
                            ScrollTrackHit::PageUp => {
                                self.state.scroll =
                                    self.state.scroll.saturating_sub(content.height as usize)
                            }
                            ScrollTrackHit::PageDown => {
                                self.state.scroll =
                                    self.state.scroll.saturating_add(content.height as usize)
                            }
                            ScrollTrackHit::PageLeft => {
                                self.state.x_scroll =
                                    self.state.x_scroll.saturating_sub(content.width as usize)
                            }
                            ScrollTrackHit::PageRight => {
                                self.state.x_scroll =
                                    self.state.x_scroll.saturating_add(content.width as usize)
                            }
                        }
                        return EventResult::Handled;
                    }
                }
                if let Some(index) =
                    rendered_row_index_from_point(&self.rendered_row_areas, column, row).or_else(
                        || {
                            row_index_from_point(
                                area,
                                &self.state,
                                &self.visuals,
                                self.chrome.visual(),
                                self.max_row_width(),
                                rows.len(),
                                column,
                                row,
                            )
                        },
                    )
                {
                    let can_expand = rows.get(index).is_some_and(|tree_row| tree_row.can_expand);
                    let chevron_hit =
                        rendered_row_index_from_point(&self.rendered_chevron_areas, column, row)
                            == Some(index);
                    self.select_row(index, &rows, window_rows, bus);
                    if can_expand && chevron_hit {
                        let _ = self.toggle_selected_node(false, bus);
                    }
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseDrag { column, row } => {
                let Some(drag) = self.scroll_drag else {
                    return EventResult::Bubble;
                };
                let content = tree_content_area(area, &self.state, self.chrome.visual());
                if content.width == 0 || content.height == 0 {
                    return EventResult::Bubble;
                }
                let pane = tree_scroll_pane_state(&self.state, self.max_row_width(), rows.len())
                    .with_window_size(content.height as usize, content.width as usize);
                if let Some(offset) = drag_scroll_to_offset(content, &pane, drag, column, row) {
                    match drag.target {
                        crate::components::scroll_pane::ScrollThumbHit::Vertical => {
                            let mut next = pane.clone();
                            next.offset = offset;
                            bus.publish(build_scroll_action(
                                &self.id,
                                &next,
                                ScrollActionKind::Dragged(crate::traits::ScrollAxis::Vertical),
                            ));
                            self.state.scroll = offset
                        }
                        crate::components::scroll_pane::ScrollThumbHit::Horizontal => {
                            let mut next = pane.clone();
                            next.x_offset = offset;
                            bus.publish(build_scroll_action(
                                &self.id,
                                &next,
                                ScrollActionKind::Dragged(crate::traits::ScrollAxis::Horizontal),
                            ));
                            self.state.x_scroll = offset
                        }
                    }
                    return EventResult::Handled;
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseUp { .. } => {
                if let Some(drag) = self.scroll_drag {
                    let content = tree_content_area(area, &self.state, self.chrome.visual());
                    if content.width > 0 && content.height > 0 {
                        let pane =
                            tree_scroll_pane_state(&self.state, self.max_row_width(), rows.len())
                                .with_window_size(content.height as usize, content.width as usize);
                        bus.publish(build_scroll_action(
                            &self.id,
                            &pane,
                            ScrollActionKind::DragEnd(match drag.target {
                                crate::components::scroll_pane::ScrollThumbHit::Vertical => {
                                    crate::traits::ScrollAxis::Vertical
                                }
                                crate::components::scroll_pane::ScrollThumbHit::Horizontal => {
                                    crate::traits::ScrollAxis::Horizontal
                                }
                            }),
                        ));
                    }
                }
                self.scroll_drag = None;
                EventResult::Bubble
            }
            _ => EventResult::Bubble,
        }
    }

    fn handle_action(&mut self, action: &crate::traits::UiAction) {
        let id = self.id.clone().into();
        if let Some((axis, value)) = scroll_action_offset(action, &id) {
            match axis {
                crate::traits::ScrollAxis::Vertical => self.state.scroll = value,
                crate::traits::ScrollAxis::Horizontal => self.state.x_scroll = value,
            }
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for TreeView<Id> {
    fn render_with_context(
        &self,
        frame: &mut Frame<'_>,
        area: ratatui::layout::Rect,
        ctx: &ComponentContext,
    ) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(resolved_theme.clone());
        let border = resolved
            .chrome
            .resolved_visual(&resolved_theme, self.focused, false);
        draw_tree_view(
            frame,
            area,
            &resolved.state,
            &resolved.visuals,
            &border,
            &resolved_theme,
            self.focused,
            &self.rendered_row_areas,
            &self.rendered_chevron_areas,
        );
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for TreeView<Id> {
    fn size_hint(&self) -> SizeHint {
        let rows = self.flat_rows();
        let mut preferred_width = rows.iter().map(|row| row.width as u16).max().unwrap_or(1);
        let mut preferred_height = rows.len().min(u16::MAX as usize) as u16;
        let border = self.chrome.visual();
        preferred_width = preferred_width
            .saturating_add(self.state.padding.width_overhead())
            .saturating_add(border.width_overhead());
        preferred_height = preferred_height
            .saturating_add(self.state.padding.height_overhead())
            .saturating_add(border.height_overhead());
        let min = ComponentSize::new(
            1u16.saturating_add(border.width_overhead()),
            1u16.saturating_add(border.height_overhead()),
        );
        let preferred = self.size_constraint.apply_to(ComponentSize::new(
            preferred_width.max(1),
            preferred_height.max(1),
        ));
        let min = self.size_constraint.apply_to(min);
        SizeHint::new(min, preferred, None)
    }
}

impl<Id: Clone + Eq + Hash + 'static> SetValue for TreeView<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        let ComponentValue::Text(node_id) = value else {
            return false;
        };
        if expand_path_to_node(&mut self.state.nodes, &node_id) {
            self.state.selected = Some(node_id);
            true
        } else {
            false
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for TreeView<Id> {
    fn value(&self) -> ComponentValue {
        self.state
            .selected
            .clone()
            .map(ComponentValue::Text)
            .unwrap_or_else(|| ComponentValue::Text(String::new()))
    }
}

pub fn draw_tree_view(
    frame: &mut Frame,
    area: ratatui::layout::Rect,
    state: &TreeViewState,
    visuals: &ComponentVisuals,
    border: &BorderStyle,
    theme: &Theme,
    focused: bool,
    rendered_row_areas: &RefCell<Vec<(usize, ratatui::layout::Rect)>>,
    rendered_chevron_areas: &RefCell<Vec<(usize, ratatui::layout::Rect)>>,
) {
    let outer = inset_rect(area, state.padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return;
    }

    let content = tree_content_area(area, state, border);
    if content.width == 0 || content.height == 0 {
        let _ = border.render(frame, outer);
        return;
    }

    let _ = border.render(frame, outer);

    let rows = {
        let mut flat = Vec::new();
        flatten_nodes(&state.nodes, None, &mut Vec::new(), visuals, &mut flat);
        flat
    };
    let pane = tree_scroll_pane_state(
        state,
        rows.iter().map(|row| row.width).max().unwrap_or(0),
        rows.len(),
    )
    .with_window_size(content.height as usize, content.width as usize)
    .with_theme(theme, focused);

    draw_scroll_pane(
        frame,
        content,
        &pane,
        |frame, content_area, y_range, x_range| {
            let row_w = x_range.1.saturating_sub(x_range.0);
            let visible_count = y_range.1.min(rows.len()).saturating_sub(y_range.0);
            let mut cached_rows = Vec::with_capacity(visible_count);
            let mut cached_chevrons = Vec::new();
            for (local_row, index) in (y_range.0..y_range.1.min(rows.len())).enumerate() {
                let row = &rows[index];
                let style = if state.selected.as_deref() == Some(row.id.as_str()) {
                    visuals.style(VIS_SELECTED_STYLE).unwrap_or_default()
                } else if state.hovered_row == Some(index) {
                    visuals.style(VIS_HOVERED_STYLE).unwrap_or_default()
                } else {
                    visuals.style(VIS_TEXT_STYLE).unwrap_or_default()
                };
                let row_area = ratatui::layout::Rect::new(
                    content_area.x,
                    content_area.y.saturating_add(local_row as u16),
                    content_area.width,
                    1,
                );
                cached_rows.push((index, row_area));
                if let Some(chevron_area) = chevron_rect_for_row(row, row_area, x_range.0) {
                    cached_chevrons.push((index, chevron_area));
                }
                frame.render_widget(
                    Paragraph::new(build_row_line(row, visuals, style, x_range.0, row_w)),
                    row_area,
                );
            }
            *rendered_row_areas.borrow_mut() = cached_rows;
            *rendered_chevron_areas.borrow_mut() = cached_chevrons;
            for local_row in visible_count..content_area.height as usize {
                let row_area = ratatui::layout::Rect::new(
                    content_area.x,
                    content_area.y.saturating_add(local_row as u16),
                    content_area.width,
                    1,
                );
                frame.render_widget(Paragraph::new(" ".repeat(row_w)), row_area);
            }
        },
    );
}

fn chevron_rect_for_row(
    row: &FlatTreeRow,
    row_area: ratatui::layout::Rect,
    x_offset: usize,
) -> Option<ratatui::layout::Rect> {
    if row.chevron_prefix.is_empty() {
        return None;
    }

    let chevron_width = screen_width(row.chevron_prefix.trim_end()).min(u16::MAX as usize) as u16;
    if chevron_width == 0 {
        return None;
    }

    let chevron_start =
        screen_width(&row.guide_prefix).saturating_add(screen_width(&row.branch_prefix));
    let chevron_end = chevron_start.saturating_add(chevron_width as usize);

    if chevron_end <= x_offset {
        return None;
    }

    let visible_start = chevron_start.saturating_sub(x_offset);
    let visible_width = chevron_end
        .saturating_sub(x_offset.saturating_add(visible_start))
        .min(row_area.width as usize) as u16;
    if visible_start >= row_area.width as usize || visible_width == 0 {
        return None;
    }

    Some(ratatui::layout::Rect::new(
        row_area.x.saturating_add(visible_start as u16),
        row_area.y,
        visible_width,
        1,
    ))
}

fn rendered_row_index_from_point(
    rendered_row_areas: &RefCell<Vec<(usize, ratatui::layout::Rect)>>,
    column: u16,
    row: u16,
) -> Option<usize> {
    rendered_row_areas
        .borrow()
        .iter()
        .find_map(|(index, area)| {
            (column >= area.x
                && column < area.x.saturating_add(area.width)
                && row >= area.y
                && row < area.y.saturating_add(area.height))
            .then_some(*index)
        })
}

fn build_row_line(
    row: &FlatTreeRow,
    visuals: &ComponentVisuals,
    base_style: Style,
    start: usize,
    width: usize,
) -> Line<'static> {
    let mut spans = Vec::new();
    let mut segments = build_segments(row, visuals, base_style);
    let mut col = 0usize;
    let end = start.saturating_add(width);

    for (text, style) in segments.drain(..) {
        for ch in text.chars() {
            let next = col.saturating_add(1);
            if next <= start {
                col = next;
                continue;
            }
            if col >= end {
                break;
            }
            spans.push(Span::styled(ch.to_string(), style));
            col = next;
        }
        if col >= end {
            break;
        }
    }

    while col < end {
        spans.push(Span::styled(" ".to_string(), base_style));
        col += 1;
    }

    Line::from(spans)
}

fn build_segments(
    row: &FlatTreeRow,
    visuals: &ComponentVisuals,
    base_style: Style,
) -> Vec<(String, Style)> {
    let mut segments = Vec::new();
    let label_style = base_style;
    let chevron_style = base_style.bg(TuiColor::Reset);
    let guide_style = visuals
        .style(VIS_GUIDE_STYLE)
        .unwrap_or_default()
        .bg(TuiColor::Reset);

    if !row.guide_prefix.is_empty() {
        segments.push((row.guide_prefix.clone(), guide_style));
    }
    if !row.branch_prefix.is_empty() {
        segments.push((row.branch_prefix.clone(), guide_style));
    }
    if !row.chevron_prefix.is_empty() {
        segments.push((row.chevron_prefix.clone(), chevron_style));
    }
    segments.push((row.label.clone(), label_style));
    segments
}

fn tree_scroll_pane_state(
    state: &TreeViewState,
    total_cols: usize,
    total_rows: usize,
) -> ScrollPaneState {
    ScrollPaneState {
        offset: state.scroll,
        total_items: total_rows,
        window_items: 0,
        x_offset: state.x_scroll,
        total_cols,
        window_cols: 0,
        rail_style: Style::default().fg(Color::DarkGray),
        thumb_style: Style::default().fg(Color::LightCyan),
        show_scrollbar: true,
        show_horizontal_scrollbar: true,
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

fn row_index_from_point(
    area: ratatui::layout::Rect,
    state: &TreeViewState,
    _visuals: &ComponentVisuals,
    border: &BorderStyle,
    total_cols: usize,
    total_rows: usize,
    column: u16,
    row: u16,
) -> Option<usize> {
    let content = tree_content_area(area, state, border);
    if content.width == 0 || content.height == 0 {
        return None;
    }
    let pane = tree_scroll_pane_state(state, total_cols, total_rows)
        .with_window_size(content.height as usize, content.width as usize);
    let rects = compute_scrollbar_rects(content, &pane);
    let content_w = rects
        .vertical
        .map(|rect| rect.x.saturating_sub(content.x))
        .unwrap_or(content.width);
    let content_h = rects
        .horizontal
        .map(|rect| rect.y.saturating_sub(content.y))
        .unwrap_or(content.height);
    if content_w == 0 || content_h == 0 {
        return None;
    }
    if column < content.x
        || column >= content.x.saturating_add(content_w)
        || row < content.y
        || row >= content.y.saturating_add(content_h)
    {
        return None;
    }
    let effective = pane.with_window_size(content_h as usize, content_w as usize);
    let visible = effective.visible_range();
    for (local_row, index) in (visible.0..visible.1.min(total_rows)).enumerate() {
        let row_area = ratatui::layout::Rect::new(
            content.x,
            content.y.saturating_add(local_row as u16),
            content_w,
            1,
        );
        if column >= row_area.x
            && column < row_area.x.saturating_add(row_area.width)
            && row >= row_area.y
            && row < row_area.y.saturating_add(row_area.height)
        {
            return Some(index);
        }
    }
    None
}

fn visible_window_rows(
    area: ratatui::layout::Rect,
    state: &TreeViewState,
    border: &BorderStyle,
) -> usize {
    let content = tree_content_area(area, state, border);
    content.height.max(1) as usize
}

fn tree_content_area(
    area: ratatui::layout::Rect,
    state: &TreeViewState,
    border: &BorderStyle,
) -> ratatui::layout::Rect {
    let outer = inset_rect(area, state.padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return ratatui::layout::Rect::new(outer.x, outer.y, 0, 0);
    }
    border
        .content_area(outer)
        .map(|inner| inset_rect(inner, state.padding.padding))
        .unwrap_or_else(|| ratatui::layout::Rect::new(outer.x, outer.y, 0, 0))
}

fn flatten_nodes(
    nodes: &[TreeNode],
    parent_key: Option<&str>,
    ancestors_have_next: &mut Vec<bool>,
    visuals: &ComponentVisuals,
    rows: &mut Vec<FlatTreeRow>,
) {
    for (index, node) in nodes.iter().enumerate() {
        let is_last = index + 1 == nodes.len();
        let mut guide_prefix = String::new();
        for has_next in ancestors_have_next.iter().copied() {
            if has_next {
                guide_prefix.push_str(visuals.text(VIS_GLYPH_VERTICAL).unwrap_or("\u{2502}"));
            } else {
                guide_prefix.push(' ');
            }
            guide_prefix.push(' ');
        }
        let mut branch_prefix = String::new();
        if parent_key.is_some() {
            branch_prefix.push_str(if is_last {
                visuals
                    .text(VIS_GLYPH_LAST_BRANCH)
                    .unwrap_or("\u{2514}\u{2500}")
            } else {
                visuals.text(VIS_GLYPH_BRANCH).unwrap_or("\u{251C}\u{2500}")
            });
        }
        let mut chevron_prefix = String::new();
        if node.can_expand() {
            if node.expanded {
                chevron_prefix.push_str(visuals.text(VIS_GLYPH_EXPANDED).unwrap_or("\u{25BE}"));
            } else {
                chevron_prefix.push_str(visuals.text(VIS_GLYPH_COLLAPSED).unwrap_or("\u{25B8}"));
            }
        } else {
            chevron_prefix.push(' ');
        }
        chevron_prefix.push(' ');
        let width = screen_width(&guide_prefix)
            .saturating_add(screen_width(&branch_prefix))
            .saturating_add(screen_width(&chevron_prefix))
            .saturating_add(screen_width(&node.label));

        rows.push(FlatTreeRow {
            id: node.id.clone(),
            label: node.label.clone(),
            parent_id: parent_key.map(str::to_string),
            guide_prefix,
            branch_prefix,
            chevron_prefix,
            width,
            can_expand: node.can_expand(),
        });

        if node.expanded {
            ancestors_have_next.push(!is_last);
            flatten_nodes(
                &node.children,
                Some(&node.id),
                ancestors_have_next,
                visuals,
                rows,
            );
            ancestors_have_next.pop();
        }
    }
}

fn find_node_mut<'a>(nodes: &'a mut [TreeNode], node_id: &str) -> Option<&'a mut TreeNode> {
    for node in nodes {
        if node.id == node_id {
            return Some(node);
        }
        if let Some(found) = find_node_mut(&mut node.children, node_id) {
            return Some(found);
        }
    }
    None
}

fn expand_path_to_node(nodes: &mut [TreeNode], node_id: &str) -> bool {
    for node in nodes {
        if node.id == node_id {
            return true;
        }
        if expand_path_to_node(&mut node.children, node_id) {
            node.expanded = true;
            return true;
        }
    }
    false
}
