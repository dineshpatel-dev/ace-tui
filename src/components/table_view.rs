use std::cell::RefCell;
use std::collections::HashSet;
use std::hash::Hash;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::components::border::{BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::components::padding::{Padding, inset_rect};
use crate::components::scroll_pane::{
    ScrollActionKind, ScrollArrowHit, ScrollDragState, ScrollPaneState, ScrollThumbHit,
    ScrollTrackHit, build_scroll_action, build_scroll_action_step, compute_scrollbar_rects,
    drag_scroll_to_offset, draw_scroll_pane, effective_scroll_pane_state, scroll_action_offset,
    scroll_arrow_hit, scroll_corner_hit, scroll_track_hit, start_scroll_drag,
};
use crate::system::{EventBus, Id as CoreId, TooltipTarget};
use crate::text::{clip_to_width, screen_width};
use crate::themes::{
    THEME_BORDER, THEME_BORDER_FOCUS, THEME_BORDER_TYPE, THEME_NORMAL, THEME_PRIMARY,
    THEME_TABLE_FILTER_ACTIVE, THEME_TABLE_FILTER_INACTIVE, THEME_TABLE_SORT_ASC,
    THEME_TABLE_SORT_DESC, THEME_TABLE_SORT_NONE, Theme,
};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentVisuals, EventResult, Focusable,
    HandleEvent, Identified, Render, RenderBuffer, SizeConstraint, SizeHint, SortOrder,
    ThemeBinding, Themed, UiAction, UiRawEvent,
};

pub trait TableCellComponent: Component + Focusable + HandleEvent + RenderBuffer {}

impl<T: Component + Focusable + HandleEvent + RenderBuffer> TableCellComponent for T {}

#[derive(Clone)]
pub enum TableCell {
    Text(String),
    /// Like `Text` but with a per-cell foreground/background style override.
    StyledText {
        text: String,
        style: Style,
    },
    /// Like `Text` but shows a distinct string in the tooltip instead of the cell text.
    TextWithTooltip {
        text: String,
        tooltip: String,
    },
    Component(Rc<RefCell<dyn TableCellComponent>>),
}

impl TableCell {
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(value.into())
    }

    /// Apply a style override to this cell. Converts `Text` or `StyledText` to `StyledText`.
    pub fn with_style(self, style: Style) -> Self {
        let text = match self {
            Self::Text(t) | Self::StyledText { text: t, .. } => t,
            other => return other,
        };
        Self::StyledText { text, style }
    }

    pub fn text_with_tooltip(text: impl Into<String>, tooltip: impl Into<String>) -> Self {
        Self::TextWithTooltip {
            text: text.into(),
            tooltip: tooltip.into(),
        }
    }

    pub fn component(component: Rc<RefCell<dyn TableCellComponent>>) -> Self {
        Self::Component(component)
    }

    fn display_text(&self) -> Option<&str> {
        match self {
            Self::Text(t)
            | Self::StyledText { text: t, .. }
            | Self::TextWithTooltip { text: t, .. } => Some(t),
            Self::Component(_) => None,
        }
    }

    fn cell_style(&self) -> Option<Style> {
        match self {
            Self::StyledText { style, .. } => Some(*style),
            _ => None,
        }
    }

    fn tooltip_text(&self) -> Option<&str> {
        match self {
            Self::TextWithTooltip { tooltip, .. } => Some(tooltip),
            Self::Text(t) | Self::StyledText { text: t, .. } => Some(t),
            Self::Component(_) => None,
        }
    }
}

#[derive(Clone)]
pub struct TableRow {
    pub id: String,
    pub cells: Vec<TableCell>,
    pub children: Vec<TableRow>,
    pub expanded: bool,
}

impl TableRow {
    pub fn new(id: impl Into<String>, cells: Vec<TableCell>) -> Self {
        Self {
            id: id.into(),
            cells,
            children: Vec::new(),
            expanded: false,
        }
    }

    pub fn with_children(mut self, children: Vec<TableRow>) -> Self {
        self.children = children;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    fn can_expand(&self) -> bool {
        !self.children.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct TableColumn {
    pub header: String,
    pub width: u16,
    pub alignment: TableColumnAlignment,
    /// Header alignment override. When `None` (default) the header uses the
    /// same alignment as the cells. Set this to align the header differently
    /// (e.g. left-aligned header over centred values).
    pub header_alignment: Option<TableColumnAlignment>,
    /// If `true`, clicking the column header cycles the sort order (default: `true`).
    pub sortable: bool,
    /// If `true`, a sort-order glyph is rendered at the right edge of the header cell (default: `true`).
    pub show_sort: bool,
    /// If `true`, a filter input is shown in the filter row for this column (default: `false`).
    pub filterable: bool,
}

impl TableColumn {
    pub fn new(header: impl Into<String>, width: u16, alignment: TableColumnAlignment) -> Self {
        Self {
            header: header.into(),
            width,
            alignment,
            header_alignment: None,
            sortable: true,
            show_sort: true,
            filterable: false,
        }
    }

    /// Override just the header alignment. Cells keep `self.alignment`.
    pub fn with_header_alignment(mut self, alignment: TableColumnAlignment) -> Self {
        self.header_alignment = Some(alignment);
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableColumnAlignment {
    Auto,
    Left,
    Center,
    Right,
}

#[derive(Clone)]
pub struct TableViewState {
    pub columns: Vec<TableColumn>,
    pub rows: Vec<TableRow>,
    pub scroll: usize,
    pub x_scroll: usize,
    pub header_style: Style,
    pub column_separator: Option<char>,
    pub hovered_row: Option<usize>,
    pub selected_row: Option<String>,
    pub padding: Padding,
    pub row_checkboxes: bool,
    pub tree_rows: bool,
    pub selected_rows: HashSet<String>,
    pub selected_row_style: Style,
    pub hovered_row_style: Style,
    pub row_highlight_enabled: bool,
    pub underline_header_row: bool,
    pub body_style: Style,
    pub sort_column: Option<usize>,
    pub sort_order: SortOrder,
    pub column_filter_values: Vec<Option<std::collections::HashSet<String>>>,
}

#[derive(Clone)]
struct TableFilterPopup {
    col: usize,
    sort_order: SortOrder,
    search: String,
    all_values: Vec<String>,
    visible_values: Vec<String>,
    checked: HashSet<String>,
    highlighted: usize,
    scroll: usize,
    // theme-resolved styles (resolved once at open time)
    text_style: Style,
    highlight_style: Style,
    check_style: Style,
    checked_glyph: String,
    unchecked_glyph: String,
}

impl TableFilterPopup {
    fn new(
        col: usize,
        sort_order: SortOrder,
        all_values: Vec<String>,
        applied: Option<&HashSet<String>>,
        text_style: Style,
        highlight_style: Style,
        check_style: Style,
        checked_glyph: String,
        unchecked_glyph: String,
    ) -> Self {
        let checked = applied
            .cloned()
            .unwrap_or_else(|| all_values.iter().cloned().collect());
        let visible_values = all_values.clone();
        Self {
            col,
            sort_order,
            search: String::new(),
            all_values,
            visible_values,
            checked,
            highlighted: 0,
            scroll: 0,
            text_style,
            highlight_style,
            check_style,
            checked_glyph,
            unchecked_glyph,
        }
    }

    fn update_search(&mut self, search: String) {
        let s = search.to_lowercase();
        self.visible_values = self
            .all_values
            .iter()
            .filter(|v| v.to_lowercase().contains(&s))
            .cloned()
            .collect();
        self.search = search;
        self.highlighted = 0;
        self.scroll = 0;
    }

    fn all_checked(&self) -> bool {
        self.visible_values.iter().all(|v| self.checked.contains(v))
    }

    fn toggle_highlighted(&mut self) {
        if self.highlighted == 0 {
            if self.all_checked() {
                for v in &self.visible_values {
                    self.checked.remove(v);
                }
            } else {
                for v in &self.visible_values {
                    self.checked.insert(v.clone());
                }
            }
        } else {
            let idx = self.scroll + self.highlighted - 1;
            if let Some(v) = self.visible_values.get(idx).cloned() {
                if self.checked.contains(&v) {
                    self.checked.remove(&v);
                } else {
                    self.checked.insert(v);
                }
            }
        }
    }

    fn scroll_down(&mut self, max_rows: usize) {
        let total = self.visible_values.len() + 1;
        if self.highlighted < total.saturating_sub(1) {
            self.highlighted += 1;
            if self.highlighted > 0 && (self.highlighted - 1) >= self.scroll + max_rows {
                self.scroll += 1;
            }
        }
    }

    fn scroll_up(&mut self) {
        if self.highlighted > 0 {
            self.highlighted -= 1;
            if self.highlighted > 0 && (self.highlighted - 1) < self.scroll {
                self.scroll = self.scroll.saturating_sub(1);
            } else if self.highlighted == 0 {
                self.scroll = 0;
            }
        }
    }

    fn applied_filter(&self) -> Option<HashSet<String>> {
        if self.checked.len() == self.all_values.len()
            && self.all_values.iter().all(|v| self.checked.contains(v))
        {
            None
        } else {
            Some(self.checked.clone())
        }
    }
}

#[derive(Clone)]
pub struct TableView<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: TableViewState,
    original_rows: Vec<TableRow>,
    visuals: ComponentVisuals,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    scroll_drag: Option<ScrollDragState>,
    theme_binding: ThemeBinding,
    border_type_override: bool,
    rendered_header_checkbox: RefCell<Option<Rect>>,
    rendered_row_checkboxes: RefCell<Vec<(String, Rect)>>,
    rendered_row_toggles: RefCell<Vec<(String, Rect)>>,
    rendered_row_areas: RefCell<Vec<(usize, Rect)>>,
    rendered_filter_glyphs: RefCell<Vec<(usize, Rect)>>,
    last_left_click: Option<(String, usize, usize, Instant)>,
    filter_popup: Option<TableFilterPopup>,
    /// Cached popup area from last render pass; used to publish OverlayChanged.
    rendered_popup_area: RefCell<Option<Rect>>,
}

#[derive(Clone)]
struct FlatTableRow {
    id: String,
    depth: usize,
    cells: Vec<TableCell>,
    expanded: bool,
    can_expand: bool,
}

const TABLE_CHECKBOX_SLOT_WIDTH: usize = 3;
const VIS_CHECKBOX_CHECKED_GLYPH: &str = "checkbox_checked_glyph";
const VIS_CHECKBOX_UNCHECKED_GLYPH: &str = "checkbox_unchecked_glyph";
const VIS_CHECKBOX_GLYPH_STYLE: &str = "checkbox_glyph_style";
const VIS_TREE_TOGGLE_STYLE: &str = "tree_toggle_style";
const VIS_TREE_GLYPH_EXPANDED: &str = "tree_glyph_expanded";
const VIS_TREE_GLYPH_COLLAPSED: &str = "tree_glyph_collapsed";

impl<Id: Clone + Eq + Hash + 'static> TableView<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: TableViewState {
                columns: Vec::new(),
                rows: Vec::new(),
                scroll: 0,
                x_scroll: 0,
                header_style: Style::default(),
                column_separator: Some('\u{2502}'),
                hovered_row: None,
                selected_row: None,
                padding: Padding::default(),
                row_checkboxes: false,
                tree_rows: false,
                selected_rows: HashSet::new(),
                selected_row_style: Style::default().bg(Color::Blue).fg(Color::White),
                hovered_row_style: Style::default().bg(Color::Indexed(18)),
                row_highlight_enabled: true,
                underline_header_row: false,
                body_style: Style::default(),
                sort_column: None,
                sort_order: SortOrder::None,
                column_filter_values: Vec::new(),
            },
            original_rows: Vec::new(),
            visuals: {
                let mut visuals = ComponentVisuals::default();
                visuals.set_text(VIS_CHECKBOX_CHECKED_GLYPH, "\u{2611}");
                visuals.set_text(VIS_CHECKBOX_UNCHECKED_GLYPH, "\u{2610}");
                visuals.set_style(VIS_CHECKBOX_GLYPH_STYLE, Style::default().fg(Color::White));
                visuals.set_style(VIS_TREE_TOGGLE_STYLE, Style::default().fg(Color::White));
                visuals.set_text(VIS_TREE_GLYPH_EXPANDED, "\u{25BE}");
                visuals.set_text(VIS_TREE_GLYPH_COLLAPSED, "\u{25B8}");
                visuals
            },
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.table.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            scroll_drag: None,
            theme_binding: ThemeBinding::default(),
            border_type_override: false,
            rendered_header_checkbox: RefCell::new(None),
            rendered_row_checkboxes: RefCell::new(Vec::new()),
            rendered_row_toggles: RefCell::new(Vec::new()),
            rendered_row_areas: RefCell::new(Vec::new()),
            rendered_filter_glyphs: RefCell::new(Vec::new()),
            last_left_click: None,
            filter_popup: None,
            rendered_popup_area: RefCell::new(None),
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

    pub fn with_columns(mut self, columns: Vec<TableColumn>) -> Self {
        let n = columns.len();
        self.state.columns = columns;
        if self.state.column_filter_values.len() != n {
            self.state.column_filter_values = vec![None; n];
        }
        self
    }

    pub fn with_rows(mut self, rows: Vec<TableRow>) -> Self {
        self.original_rows = rows.clone();
        self.state.rows = rows;
        self
    }

    pub fn set_rows(&mut self, rows: Vec<TableRow>) {
        self.original_rows = rows.clone();
        self.state.rows = rows;
        // Resize filter values to match column count, preserving existing entries.
        let n = self.state.columns.len();
        self.state.column_filter_values.resize(n, None);
        self.apply_sort_and_filter();
    }

    pub fn with_scroll(mut self, scroll: usize) -> Self {
        self.state.scroll = scroll;
        self
    }

    pub fn with_x_scroll(mut self, x_scroll: usize) -> Self {
        self.state.x_scroll = x_scroll;
        self
    }

    pub fn with_header_style(mut self, header_style: Style) -> Self {
        self.state.header_style = header_style;
        self
    }

    pub fn with_border_style(mut self, border_style: Style) -> Self {
        self.chrome
            .set_visual(self.chrome.visual().clone().with_style(border_style));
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
            self.border_type_override = true;
            self.chrome.set_border_type(border_type);
        }
        self
    }

    pub fn with_column_separator(mut self, column_separator: Option<char>) -> Self {
        self.state.column_separator = column_separator;
        self
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
        self
    }

    pub fn with_row_checkboxes(mut self, enabled: bool) -> Self {
        self.state.row_checkboxes = enabled;
        self
    }

    pub fn with_tree_rows(mut self, enabled: bool) -> Self {
        self.state.tree_rows = enabled;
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

    pub fn with_underline_header_row(mut self, underline: bool) -> Self {
        self.state.underline_header_row = underline;
        self
    }

    pub fn with_row_highlight(mut self, enabled: bool) -> Self {
        self.state.row_highlight_enabled = enabled;
        self
    }

    pub fn with_size(mut self, width: Option<u16>, height: Option<u16>) -> Self {
        self.size_constraint = SizeConstraint::new(width, height);
        self
    }

    pub fn tooltip_at(&self, area: Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        let content = table_content_area(area, &self.state, self.chrome.visual())?;
        let body_area = table_body_area(content)?;
        if column < body_area.x
            || column >= body_area.x.saturating_add(body_area.width)
            || row < body_area.y
            || row >= body_area.y.saturating_add(body_area.height)
        {
            return None;
        }

        let rows = self.flat_rows();
        let pane = table_scroll_pane_state(&self.state, &rows)
            .with_window_size(body_area.height as usize, body_area.width as usize);
        let row_visual = pane
            .visible_range()
            .0
            .saturating_add(row.saturating_sub(body_area.y) as usize);
        let row_index = visual_row_to_table_row(&rows, row_visual)?;
        let row_data = rows.get(row_index)?;
        let visible_x_start = pane.visible_x_range().0;
        let absolute_x =
            visible_x_start.saturating_add(column.saturating_sub(body_area.x) as usize);
        let column_index = table_column_at_x(&self.state, absolute_x)?;
        let text = row_data
            .cells
            .get(column_index)
            .and_then(|c| c.tooltip_text())
            .unwrap_or(&row_data.id)
            .to_string();
        Some(TooltipTarget {
            id: self.id.clone(),
            text,
            area: Rect::new(column, row, 1, 1),
            delay_ms: None,
            item_id: Some(row_data.id.clone()),
            row: Some(row_index),
            column: Some(column_index),
        })
    }

    fn flat_rows(&self) -> Vec<FlatTableRow> {
        let mut flat = Vec::new();
        flatten_table_rows(&self.state.rows, 0, &mut flat);
        flat
    }

    fn all_row_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        collect_row_ids(&self.state.rows, &mut ids);
        ids
    }

    fn emit_selection_action(&self, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        let mut selected_rows = self.state.selected_rows.iter().cloned().collect::<Vec<_>>();
        selected_rows.sort();
        bus.publish(UiAction::TableSelectionChanged {
            id: self.id.clone().into(),
            selected_rows,
        });
    }

    fn emit_row_toggled(&self, row_id: &str, expanded: bool, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        bus.publish(UiAction::TableRowToggled {
            id: self.id.clone().into(),
            row_id: row_id.to_string(),
            expanded,
        });
    }

    fn set_all_rows_selected(&mut self, selected: bool, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        let ids = self.all_row_ids();
        let before = self.state.selected_rows.clone();
        if selected {
            self.state.selected_rows = ids.into_iter().collect();
        } else {
            self.state.selected_rows.clear();
        }
        if self.state.selected_rows != before {
            self.emit_selection_action(bus);
        }
    }

    fn toggle_row_selected(&mut self, row_id: &str, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        self.state.selected_row = Some(row_id.to_string());
        let changed = if self.state.selected_rows.contains(row_id) {
            self.state.selected_rows.remove(row_id)
        } else {
            self.state.selected_rows.insert(row_id.to_string())
        };
        if changed {
            self.emit_selection_action(bus);
        }
    }

    fn toggle_row_expanded(&mut self, row_id: &str, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        self.state.selected_row = Some(row_id.to_string());
        if let Some(row) = find_table_row_mut(&mut self.state.rows, row_id) {
            if !row.can_expand() {
                return;
            }
            row.expanded = !row.expanded;
            let expanded = row.expanded;
            let _ = row;
            self.emit_row_toggled(row_id, expanded, bus);
        }
    }

    fn select_row(&mut self, row_index: usize) {
        let rows = self.flat_rows();
        if let Some(row) = rows.get(row_index) {
            self.state.selected_row = Some(row.id.clone());
        }
    }

    fn cycle_sort(&mut self, col_idx: usize) {
        let current = if self.state.sort_column == Some(col_idx) {
            self.state.sort_order
        } else {
            SortOrder::None
        };
        let next = match current {
            SortOrder::None => SortOrder::Ascending,
            SortOrder::Ascending => SortOrder::Descending,
            SortOrder::Descending => SortOrder::None,
        };
        if next == SortOrder::None {
            self.state.sort_column = None;
        } else {
            self.state.sort_column = Some(col_idx);
        }
        self.state.sort_order = next;
        self.apply_sort_and_filter();
    }

    fn open_filter_popup(&mut self, col_idx: usize) {
        let mut values: Vec<String> = self
            .original_rows
            .iter()
            .filter_map(|r| {
                r.cells
                    .get(col_idx)
                    .and_then(|c| c.display_text().map(|t| t.to_string()))
            })
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        values.sort();
        let applied = self
            .state
            .column_filter_values
            .get(col_idx)
            .and_then(|f| f.as_ref());
        let sort_order = if self.state.sort_column == Some(col_idx) {
            self.state.sort_order
        } else {
            SortOrder::None
        };
        // Resolve styles from the current visuals (same as SelectMultiple)
        let text_style = self.state.body_style;
        let primary = self.state.selected_row_style;
        let highlight_style = primary;
        let check_style = Style::default().fg(self
            .visuals
            .style(VIS_CHECKBOX_GLYPH_STYLE)
            .and_then(|s| s.fg)
            .unwrap_or(Color::Gray));
        let checked_glyph = self
            .visuals
            .text(VIS_CHECKBOX_CHECKED_GLYPH)
            .unwrap_or("\u{2611}")
            .to_string();
        let unchecked_glyph = self
            .visuals
            .text(VIS_CHECKBOX_UNCHECKED_GLYPH)
            .unwrap_or("\u{2610}")
            .to_string();
        self.filter_popup = Some(TableFilterPopup::new(
            col_idx,
            sort_order,
            values,
            applied,
            text_style,
            highlight_style,
            check_style,
            checked_glyph,
            unchecked_glyph,
        ));
    }

    fn close_filter_popup(&mut self) {
        self.filter_popup = None;
    }

    fn apply_filter_popup(&mut self, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        if let Some(popup) = self.filter_popup.take() {
            let col = popup.col;
            // Apply sort from popup
            if popup.sort_order == SortOrder::None {
                if self.state.sort_column == Some(col) {
                    self.state.sort_column = None;
                    self.state.sort_order = SortOrder::None;
                }
            } else {
                self.state.sort_column = Some(col);
                self.state.sort_order = popup.sort_order;
            }
            bus.publish(UiAction::TableSorted {
                id: self.id.clone().into(),
                column_index: col,
                sort_order: popup.sort_order,
            });
            // Apply filter from popup
            let applied = popup.applied_filter();
            if col < self.state.column_filter_values.len() {
                self.state.column_filter_values[col] = applied.clone();
            }
            self.apply_sort_and_filter();
            bus.publish(UiAction::TableFiltered {
                id: self.id.clone().into(),
                column_index: col,
                filter_text: applied
                    .as_ref()
                    .map(|s| s.iter().cloned().collect::<Vec<_>>().join(","))
                    .unwrap_or_default(),
            });
        }
    }

    fn handle_popup_key(
        &mut self,
        key: crossterm::event::KeyEvent,
        bus: &mut EventBus,
    ) -> EventResult
    where
        Id: Into<CoreId>,
    {
        match key.code {
            crossterm::event::KeyCode::Esc => {
                self.close_filter_popup();
                EventResult::Handled
            }
            crossterm::event::KeyCode::Enter => {
                self.apply_filter_popup(bus);
                EventResult::Handled
            }
            crossterm::event::KeyCode::Up => {
                if let Some(popup) = &mut self.filter_popup {
                    popup.scroll_up();
                }
                EventResult::Handled
            }
            crossterm::event::KeyCode::Down => {
                if let Some(popup) = &mut self.filter_popup {
                    popup.scroll_down(8);
                }
                EventResult::Handled
            }
            crossterm::event::KeyCode::Char(' ') => {
                if let Some(popup) = &mut self.filter_popup {
                    popup.toggle_highlighted();
                }
                EventResult::Handled
            }
            // Tab cycles sort order: None → Ascending → Descending → None
            crossterm::event::KeyCode::Tab => {
                if let Some(popup) = &mut self.filter_popup {
                    popup.sort_order = match popup.sort_order {
                        SortOrder::None => SortOrder::Ascending,
                        SortOrder::Ascending => SortOrder::Descending,
                        SortOrder::Descending => SortOrder::None,
                    };
                }
                EventResult::Handled
            }
            crossterm::event::KeyCode::Char(c) => {
                if let Some(popup) = &mut self.filter_popup {
                    let mut s = popup.search.clone();
                    s.push(c);
                    popup.update_search(s);
                }
                EventResult::Handled
            }
            crossterm::event::KeyCode::Backspace => {
                if let Some(popup) = &mut self.filter_popup {
                    let mut s = popup.search.clone();
                    s.pop();
                    popup.update_search(s);
                }
                EventResult::Handled
            }
            _ => EventResult::Handled,
        }
    }

    fn apply_sort_and_filter(&mut self) {
        // 1. Filter from original rows
        let mut rows = self.original_rows.clone();
        for (col_idx, filter_values) in self.state.column_filter_values.iter().enumerate() {
            if let Some(include_set) = filter_values {
                rows.retain(|row| {
                    row.cells
                        .get(col_idx)
                        .and_then(|c| c.display_text())
                        .map(|t| include_set.contains(t))
                        .unwrap_or(false)
                });
            }
        }
        // 2. Sort
        if let (Some(col_idx), order) = (self.state.sort_column, self.state.sort_order) {
            if order != SortOrder::None {
                rows.sort_by(|a, b| {
                    let a_key = a
                        .cells
                        .get(col_idx)
                        .and_then(|c| c.display_text().map(str::to_string))
                        .unwrap_or_default();
                    let b_key = b
                        .cells
                        .get(col_idx)
                        .and_then(|c| c.display_text().map(str::to_string))
                        .unwrap_or_default();
                    let cmp = match (a_key.trim().parse::<f64>(), b_key.trim().parse::<f64>()) {
                        (Ok(af), Ok(bf)) => {
                            af.partial_cmp(&bf).unwrap_or(std::cmp::Ordering::Equal)
                        }
                        _ => a_key.cmp(&b_key),
                    };
                    if order == SortOrder::Descending {
                        cmp.reverse()
                    } else {
                        cmp
                    }
                });
            }
        }
        self.state.rows = rows;
    }
}

pub fn draw_table_view(
    frame: &mut Frame,
    area: Rect,
    state: &TableViewState,
    visuals: &ComponentVisuals,
    border: &BorderStyle,
    theme: &Theme,
    focused: bool,
    title: &str,
    rendered_header_checkbox: &RefCell<Option<Rect>>,
    rendered_row_checkboxes: &RefCell<Vec<(String, Rect)>>,
    rendered_row_toggles: &RefCell<Vec<(String, Rect)>>,
    rendered_row_areas: &RefCell<Vec<(usize, Rect)>>,
    rendered_filter_glyphs: &RefCell<Vec<(usize, Rect)>>,
) {
    let Some(content) = table_content_area(area, state, border) else {
        return;
    };
    let Some(body_area) = table_body_area(content) else {
        return;
    };

    let flat_rows = flat_table_rows(state);
    let pane = table_scroll_pane_state(state, &flat_rows)
        .with_window_size(body_area.height as usize, body_area.width as usize)
        .with_theme(theme, focused);
    let (start, end) = pane.visible_range();
    let rows_status = format!(
        "{}/{}",
        if state.rows.is_empty() {
            "0-0".to_string()
        } else {
            let start_row = visual_row_to_table_row(&flat_rows, start)
                .map(|row| row + 1)
                .unwrap_or(0);
            let end_row = visual_row_to_table_row(&flat_rows, end.saturating_sub(1))
                .map(|row| row + 1)
                .unwrap_or(0);
            format!("{start_row}-{end_row}")
        },
        state.rows.len()
    );
    let outer = inset_rect(area, state.padding.margin);
    if border.has_border() {
        let titled_border = border
            .clone()
            .with_title(compose_title_line(
                title,
                &rows_status,
                area.width.saturating_sub(2) as usize,
            ))
            .with_style(
                state
                    .body_style
                    .fg(border.style().fg.unwrap_or(Color::Reset)),
            );
        let _ = titled_border.render(frame, outer);
    }

    let rects = compute_scrollbar_rects(body_area, &pane);
    let header_width = rects
        .vertical
        .map(|v| v.x.saturating_sub(content.x))
        .unwrap_or(content.width);
    let header_area = Rect::new(content.x, content.y, header_width, 1);
    render_table_header(
        frame,
        state,
        visuals,
        header_area,
        pane.visible_x_range(),
        theme,
        rendered_header_checkbox,
        rendered_filter_glyphs,
    );

    draw_scroll_pane(
        frame,
        body_area,
        &pane,
        |frame, content_area, y_range, x_range| {
            frame.render_widget(Paragraph::new("").style(state.body_style), content_area);
            let mut cursor_y = content_area.y;
            let row_heights = row_heights(&flat_rows);
            let mut checkbox_hits = Vec::new();
            let mut toggle_hits = Vec::new();
            let mut row_hits = Vec::new();

            for (row_index, row) in flat_rows.iter().enumerate() {
                let row_visual_start = row_visual_offset(&row_heights, row_index);
                let row_height = row_heights[row_index];
                let row_visual_end = row_visual_start.saturating_add(row_height);
                if row_visual_end <= y_range.0 || row_visual_start >= y_range.1 {
                    continue;
                }

                let visible_start = row_visual_start.max(y_range.0);
                let visible_end = row_visual_end.min(y_range.1);
                let visible_height = visible_end.saturating_sub(visible_start) as u16;
                if visible_height == 0 {
                    continue;
                }

                let row_area =
                    Rect::new(content_area.x, cursor_y, content_area.width, visible_height);
                row_hits.push((row_index, row_area));
                let row_style = if state.row_highlight_enabled
                    && state.selected_row.as_deref() == Some(row.id.as_str())
                {
                    state.selected_row_style
                } else if state.row_highlight_enabled && state.hovered_row == Some(row_index) {
                    state.hovered_row_style
                } else {
                    state.body_style
                };
                frame.render_widget(Paragraph::new("").style(row_style), row_area);

                render_table_row(
                    frame,
                    state,
                    visuals,
                    row,
                    row_area,
                    x_range,
                    row_style,
                    &mut checkbox_hits,
                    &mut toggle_hits,
                );
                cursor_y = cursor_y.saturating_add(visible_height);
            }
            *rendered_row_checkboxes.borrow_mut() = checkbox_hits;
            *rendered_row_toggles.borrow_mut() = toggle_hits;
            *rendered_row_areas.borrow_mut() = row_hits;
        },
    );
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for TableView<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for TableView<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for TableView<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + 'static + Into<CoreId>> HandleEvent for TableView<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        // Keep AppRoot overlay_stack in sync with our popup state each event cycle.
        let cached_popup_area = *self.rendered_popup_area.borrow();
        match (cached_popup_area, self.filter_popup.is_some()) {
            (Some(r), true) => bus.publish(UiAction::OverlayChanged {
                id: self.id.clone().into(),
                rect: Some(r),
            }),
            (_, false) => bus.publish(UiAction::OverlayChanged {
                id: self.id.clone().into(),
                rect: None,
            }),
            _ => {}
        }

        match event {
            UiRawEvent::Activate => EventResult::Bubble,
            UiRawEvent::KeyPress(key) => {
                if !self.focused {
                    return EventResult::Bubble;
                }
                if self.filter_popup.is_some() {
                    return self.handle_popup_key(key, bus);
                }
                match key.code {
                    crossterm::event::KeyCode::Up => {
                        self.handle_event(area, UiRawEvent::MoveUp, bus)
                    }
                    crossterm::event::KeyCode::Down => {
                        self.handle_event(area, UiRawEvent::MoveDown, bus)
                    }
                    crossterm::event::KeyCode::Left => self.handle_event(
                        area,
                        UiRawEvent::ScrollLeft {
                            column: area.x,
                            row: area.y,
                        },
                        bus,
                    ),
                    crossterm::event::KeyCode::Right => self.handle_event(
                        area,
                        UiRawEvent::ScrollRight {
                            column: area.x,
                            row: area.y,
                        },
                        bus,
                    ),
                    _ => EventResult::Bubble,
                }
            }
            UiRawEvent::MoveUp => {
                if let Some(content) = table_content_area(area, &self.state, self.chrome.visual())
                    && let Some(body_area) = table_body_area(content)
                {
                    let pane = effective_scroll_pane_state(
                        body_area,
                        &table_scroll_pane_state(&self.state, &self.flat_rows())
                            .with_window_size(body_area.height as usize, body_area.width as usize),
                    );
                    bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Up));
                }
                EventResult::Handled
            }
            UiRawEvent::ScrollUp { .. } => {
                if let Some(content) = table_content_area(area, &self.state, self.chrome.visual())
                    && let Some(body_area) = table_body_area(content)
                {
                    let pane = effective_scroll_pane_state(
                        body_area,
                        &table_scroll_pane_state(&self.state, &self.flat_rows())
                            .with_window_size(body_area.height as usize, body_area.width as usize),
                    );
                    bus.publish(build_scroll_action_step(
                        &self.id,
                        &pane,
                        ScrollActionKind::Up,
                        3,
                    ));
                }
                EventResult::Handled
            }
            UiRawEvent::MoveDown => {
                if let Some(content) = table_content_area(area, &self.state, self.chrome.visual())
                    && let Some(body_area) = table_body_area(content)
                {
                    let pane = effective_scroll_pane_state(
                        body_area,
                        &table_scroll_pane_state(&self.state, &self.flat_rows())
                            .with_window_size(body_area.height as usize, body_area.width as usize),
                    );
                    bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Down));
                }
                EventResult::Handled
            }
            UiRawEvent::ScrollDown { .. } => {
                if let Some(content) = table_content_area(area, &self.state, self.chrome.visual())
                    && let Some(body_area) = table_body_area(content)
                {
                    let pane = effective_scroll_pane_state(
                        body_area,
                        &table_scroll_pane_state(&self.state, &self.flat_rows())
                            .with_window_size(body_area.height as usize, body_area.width as usize),
                    );
                    bus.publish(build_scroll_action_step(
                        &self.id,
                        &pane,
                        ScrollActionKind::Down,
                        3,
                    ));
                }
                EventResult::Handled
            }
            UiRawEvent::ScrollLeft { .. } => {
                if let Some(content) = table_content_area(area, &self.state, self.chrome.visual())
                    && let Some(body_area) = table_body_area(content)
                {
                    let pane = effective_scroll_pane_state(
                        body_area,
                        &table_scroll_pane_state(&self.state, &self.flat_rows())
                            .with_window_size(body_area.height as usize, body_area.width as usize),
                    );
                    bus.publish(build_scroll_action_step(
                        &self.id,
                        &pane,
                        ScrollActionKind::Left,
                        3,
                    ));
                }
                EventResult::Handled
            }
            UiRawEvent::ScrollRight { .. } => {
                if let Some(content) = table_content_area(area, &self.state, self.chrome.visual())
                    && let Some(body_area) = table_body_area(content)
                {
                    let pane = effective_scroll_pane_state(
                        body_area,
                        &table_scroll_pane_state(&self.state, &self.flat_rows())
                            .with_window_size(body_area.height as usize, body_area.width as usize),
                    );
                    bus.publish(build_scroll_action_step(
                        &self.id,
                        &pane,
                        ScrollActionKind::Right,
                        3,
                    ));
                }
                EventResult::Handled
            }
            UiRawEvent::MouseMove { column, row } => {
                self.state.hovered_row = self.row_index_at(area, column, row);
                if self.state.hovered_row.is_some() {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                if let Some(content) = table_content_area(area, &self.state, self.chrome.visual())
                    && let Some(body_area) = table_body_area(content)
                {
                    let pane = effective_scroll_pane_state(
                        body_area,
                        &table_scroll_pane_state(&self.state, &self.flat_rows())
                            .with_window_size(body_area.height as usize, body_area.width as usize),
                    );
                    if scroll_corner_hit(body_area, &pane, column, row) {
                        bus.publish(build_scroll_action(&self.id, &pane, ScrollActionKind::Down));
                        bus.publish(build_scroll_action(
                            &self.id,
                            &pane,
                            ScrollActionKind::Right,
                        ));
                        return EventResult::Handled;
                    }
                    if let Some(drag) = start_scroll_drag(body_area, &pane, column, row) {
                        bus.publish(build_scroll_action(
                            &self.id,
                            &pane,
                            ScrollActionKind::DragStart(match drag.target {
                                ScrollThumbHit::Vertical => crate::traits::ScrollAxis::Vertical,
                                ScrollThumbHit::Horizontal => crate::traits::ScrollAxis::Horizontal,
                            }),
                        ));
                        if let Some(offset) =
                            drag_scroll_to_offset(body_area, &pane, drag, column, row)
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
                    if let Some(hit) = scroll_arrow_hit(body_area, &pane, column, row) {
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
                    if let Some(hit) = scroll_track_hit(body_area, &pane, column, row) {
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
                }
                // If popup open, handle clicks inside/outside it
                if self.filter_popup.is_some() {
                    if let Some(content) =
                        table_content_area(area, &self.state, self.chrome.visual())
                    {
                        if let Some(popup) = &self.filter_popup {
                            let ranges = column_virtual_ranges(
                                &self.state.columns,
                                self.state.column_separator,
                            );
                            if let Some((col_start, _)) = ranges.get(popup.col).copied() {
                                let x_scroll = self.state.x_scroll;
                                if col_start >= x_scroll {
                                    let screen_x =
                                        content.x.saturating_add((col_start - x_scroll) as u16);
                                    let col_width = self.state.columns[popup.col].width as u16;
                                    let popup_width = col_width
                                        .max(26)
                                        .min(area.right().saturating_sub(screen_x));
                                    let list_rows = popup.visible_values.len().min(8) as u16;
                                    let popup_height = (list_rows + 5)
                                        .min(area.bottom().saturating_sub(content.y + 1));
                                    let popup_area = Rect::new(
                                        screen_x,
                                        content.y + 1,
                                        popup_width,
                                        popup_height,
                                    );
                                    let in_popup = column >= popup_area.x
                                        && column < popup_area.x + popup_area.width
                                        && row >= popup_area.y
                                        && row < popup_area.y + popup_area.height;
                                    if !in_popup {
                                        // Apply on click-outside (like Excel); Esc cancels
                                        self.apply_filter_popup(bus);
                                        return EventResult::Handled;
                                    }
                                    // Click inside popup (skip border row at popup_area.y)
                                    let inner_y = popup_area.y + 1;
                                    let inner_h = popup_area.height.saturating_sub(2);
                                    if row >= inner_y && row < inner_y + inner_h {
                                        let inner_row = (row - inner_y) as usize;
                                        if inner_row == 0 {
                                            // Sort row clicked — cycle sort order
                                            if let Some(popup) = &mut self.filter_popup {
                                                popup.sort_order = match popup.sort_order {
                                                    SortOrder::None => SortOrder::Ascending,
                                                    SortOrder::Ascending => SortOrder::Descending,
                                                    SortOrder::Descending => SortOrder::None,
                                                };
                                            }
                                        } else if inner_row > 1 {
                                            // List row clicked (inner_row 1 is search row, skip)
                                            let list_row = inner_row - 2;
                                            let list_idx = self
                                                .filter_popup
                                                .as_ref()
                                                .map(|p| p.scroll + list_row)
                                                .unwrap_or(0);
                                            if let Some(popup) = &mut self.filter_popup {
                                                popup.highlighted = list_idx;
                                                popup.toggle_highlighted();
                                            }
                                        }
                                    }
                                    return EventResult::Handled;
                                }
                            }
                        }
                    }
                    self.apply_filter_popup(bus);
                    return EventResult::Handled;
                }
                // Header row click: sort cycle and filter glyph handling
                if let Some(content) = table_content_area(area, &self.state, self.chrome.visual()) {
                    let flat_rows = self.flat_rows();
                    let pane = table_scroll_pane_state(&self.state, &flat_rows)
                        .with_window_size(content.height as usize, content.width as usize);
                    let visible_x_start = pane.visible_x_range().0;
                    let absolute_x =
                        visible_x_start.saturating_add(column.saturating_sub(content.x) as usize);
                    if row == content.y {
                        // Check filter glyph hit first
                        let filter_glyph_hit = self
                            .rendered_filter_glyphs
                            .borrow()
                            .iter()
                            .find(|(_, rect)| point_in_rect(column, row, *rect))
                            .map(|(col_idx, _)| *col_idx);
                        if let Some(col_idx) = filter_glyph_hit {
                            if self.filter_popup.as_ref().is_some_and(|p| p.col == col_idx) {
                                self.filter_popup = None;
                            } else {
                                self.open_filter_popup(col_idx);
                            }
                            return EventResult::Handled;
                        }
                        if let Some(col_idx) = table_column_at_x(&self.state, absolute_x) {
                            if self.state.columns.get(col_idx).is_some_and(|c| c.sortable) {
                                self.cycle_sort(col_idx);
                                bus.publish(UiAction::TableSorted {
                                    id: self.id.clone().into(),
                                    column_index: col_idx,
                                    sort_order: self.state.sort_order,
                                });
                                return EventResult::Handled;
                            }
                        }
                    }
                }
                if self
                    .rendered_header_checkbox
                    .borrow()
                    .is_some_and(|rect| point_in_rect(column, row, rect))
                {
                    let all_selected = !self.state.selected_rows.is_empty()
                        && self.state.selected_rows.len() == self.all_row_ids().len();
                    self.set_all_rows_selected(!all_selected, bus);
                    return EventResult::Handled;
                }
                let checkbox_hit = {
                    self.rendered_row_checkboxes
                        .borrow()
                        .iter()
                        .find(|(_, rect)| point_in_rect(column, row, *rect))
                        .map(|(row_id, _)| row_id.clone())
                };
                if let Some(row_id) = checkbox_hit {
                    self.toggle_row_selected(&row_id, bus);
                    return EventResult::Handled;
                }
                let toggle_hit = {
                    self.rendered_row_toggles
                        .borrow()
                        .iter()
                        .find(|(_, rect)| point_in_rect(column, row, *rect))
                        .map(|(row_id, _)| row_id.clone())
                };
                if let Some(row_id) = toggle_hit {
                    self.toggle_row_expanded(&row_id, bus);
                    return EventResult::Handled;
                }
                self.state.hovered_row = self.row_index_at(area, column, row);
                if let Some(row_index) = self.row_index_at(area, column, row) {
                    if let Some(column_index) = self.column_index_at(area, column, row) {
                        let flat_rows = self.flat_rows();
                        if let Some(row_data) = flat_rows.get(row_index) {
                            bus.publish(UiAction::TableCellSelected {
                                id: self.id.clone().into(),
                                row_id: row_data.id.clone(),
                                row_index,
                                column_index,
                            });
                            let now = Instant::now();
                            let is_double = self.last_left_click.as_ref().is_some_and(
                                |(last_row_id, last_row, last_col, last_at)| {
                                    last_row_id == &row_data.id
                                        && *last_row == row_index
                                        && *last_col == column_index
                                        && now.duration_since(*last_at)
                                            <= Duration::from_millis(500)
                                },
                            );
                            if is_double {
                                bus.publish(UiAction::TableCellDoubleClicked {
                                    id: self.id.clone().into(),
                                    row_id: row_data.id.clone(),
                                    row_index,
                                    column_index,
                                });
                                self.last_left_click = None;
                            } else {
                                self.last_left_click =
                                    Some((row_data.id.clone(), row_index, column_index, now));
                            }
                        }
                    }
                    self.select_row(row_index);
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDownRight { column, row } => {
                if let Some(row_index) = self.row_index_at(area, column, row)
                    && let Some(column_index) = self.column_index_at(area, column, row)
                {
                    let flat_rows = self.flat_rows();
                    if let Some(row_data) = flat_rows.get(row_index) {
                        bus.publish(UiAction::TableCellRightClicked {
                            id: self.id.clone().into(),
                            row_id: row_data.id.clone(),
                            row_index,
                            column_index,
                        });
                        self.select_row(row_index);
                        return EventResult::Handled;
                    }
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseDrag { column, row } => {
                let Some(drag) = self.scroll_drag else {
                    return EventResult::Bubble;
                };
                let Some(content) = table_content_area(area, &self.state, self.chrome.visual())
                else {
                    return EventResult::Bubble;
                };
                let Some(body_area) = table_body_area(content) else {
                    return EventResult::Bubble;
                };
                let pane = table_scroll_pane_state(&self.state, &self.flat_rows())
                    .with_window_size(body_area.height as usize, body_area.width as usize);
                if let Some(offset) = drag_scroll_to_offset(body_area, &pane, drag, column, row) {
                    match drag.target {
                        ScrollThumbHit::Vertical => {
                            let mut next = pane.clone();
                            next.offset = offset;
                            bus.publish(build_scroll_action(
                                &self.id,
                                &next,
                                ScrollActionKind::Dragged(crate::traits::ScrollAxis::Vertical),
                            ));
                            self.state.scroll = offset
                        }
                        ScrollThumbHit::Horizontal => {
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
                if let Some(drag) = self.scroll_drag
                    && let Some(content) =
                        table_content_area(area, &self.state, self.chrome.visual())
                    && let Some(body_area) = table_body_area(content)
                {
                    let pane = table_scroll_pane_state(&self.state, &self.flat_rows())
                        .with_window_size(body_area.height as usize, body_area.width as usize);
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

impl<Id: Clone + Eq + Hash + 'static> Render for TableView<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let resolved_theme = self.theme_binding.resolve(&ctx.theme);
        let mut themed = self.clone();
        themed.apply_theme_to_self(resolved_theme.clone());
        let state = themed.state.clone();
        let mut border = themed.chrome.visual().clone();
        if self.focused
            && let Some(style) = self.chrome.focused_border_style()
        {
            border = border.with_style(style);
        }
        draw_table_view(
            frame,
            area,
            &state,
            &themed.visuals,
            &border,
            &resolved_theme,
            self.focused,
            self.chrome.border().title_text().unwrap_or(""),
            &self.rendered_header_checkbox,
            &self.rendered_row_checkboxes,
            &self.rendered_row_toggles,
            &self.rendered_row_areas,
            &self.rendered_filter_glyphs,
        );
        let mut new_popup_area: Option<Rect> = None;
        if let Some(popup) = &self.filter_popup {
            if let Some(content) = table_content_area(area, &state, &border) {
                let ranges = column_virtual_ranges(&state.columns, state.column_separator);
                if let Some((col_start, _)) = ranges.get(popup.col).copied() {
                    let x_scroll = state.x_scroll;
                    if col_start >= x_scroll {
                        let screen_x = content.x.saturating_add((col_start - x_scroll) as u16);
                        let col_width = state.columns[popup.col].width as u16;
                        let col_header = state
                            .columns
                            .get(popup.col)
                            .map(|c| c.header.as_str())
                            .unwrap_or("");
                        let popup_width =
                            col_width.max(26).min(area.right().saturating_sub(screen_x));
                        let list_rows = popup.visible_values.len().min(8) as u16;
                        let popup_height =
                            (list_rows + 5).min(area.bottom().saturating_sub(content.y + 1));
                        if popup_width >= 6 && popup_height >= 5 {
                            let popup_area =
                                Rect::new(screen_x, content.y + 1, popup_width, popup_height);
                            render_filter_popup(
                                frame,
                                popup,
                                popup_area,
                                &resolved_theme,
                                col_header,
                            );
                            new_popup_area = Some(popup_area);
                        }
                    }
                }
            }
        }
        *self.rendered_popup_area.borrow_mut() = new_popup_area;
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for TableView<Id> {
    fn size_hint(&self) -> SizeHint {
        let separator_count = self.state.columns.len().saturating_sub(1) as u16;
        let content_width = self
            .state
            .columns
            .iter()
            .map(|column| column.width)
            .fold(0u16, u16::saturating_add)
            .saturating_add(separator_count);
        let flat_rows = self.flat_rows();
        let content_height = row_heights(&flat_rows)
            .into_iter()
            .sum::<usize>()
            .min(u16::MAX as usize) as u16
            + 1;
        let border = self.chrome.visual();
        let min_height = 1u16.saturating_add(border.height_overhead());
        let preferred = self.size_constraint.apply_to(ComponentSize::new(
            content_width
                .saturating_add(self.state.padding.width_overhead())
                .saturating_add(border.width_overhead()),
            content_height
                .saturating_add(self.state.padding.height_overhead())
                .saturating_add(border.height_overhead())
                .max(min_height),
        ));
        let min = self.size_constraint.apply_to(ComponentSize::new(
            (self.state.columns.len().max(1).min(u16::MAX as usize) as u16)
                .saturating_add(border.width_overhead()),
            min_height.saturating_add(self.state.padding.height_overhead()),
        ));
        SizeHint::new(min, preferred, None)
    }
}

impl<Id: Clone + Eq + Hash + 'static> TableView<Id> {
    fn row_index_at(&self, area: Rect, x: u16, y: u16) -> Option<usize> {
        self.rendered_row_areas
            .borrow()
            .iter()
            .find(|(_, rect)| point_in_rect(x, y, *rect))
            .map(|(row_index, _)| *row_index)
            .or_else(|| table_row_index_from_point(area, &self.state, self.chrome.visual(), x, y))
    }

    fn column_index_at(&self, area: Rect, x: u16, y: u16) -> Option<usize> {
        table_column_index_from_point(area, &self.state, self.chrome.visual(), x, y)
    }
}

pub fn table_row_index_from_point(
    area: Rect,
    state: &TableViewState,
    border: &BorderStyle,
    x: u16,
    y: u16,
) -> Option<usize> {
    let flat_rows = flat_table_rows(state);
    let Some(content) = table_content_area(area, state, border) else {
        return None;
    };
    let Some(body_area) = table_body_area(content) else {
        return None;
    };
    let pane = table_scroll_pane_state(state, &flat_rows)
        .with_window_size(body_area.height as usize, body_area.width as usize);
    let rects = compute_scrollbar_rects(body_area, &pane);
    let content_w = rects
        .vertical
        .map(|v| v.x.saturating_sub(body_area.x))
        .unwrap_or(body_area.width);
    let content_h = rects
        .horizontal
        .map(|h| h.y.saturating_sub(body_area.y))
        .unwrap_or(body_area.height);
    if content_w == 0 || content_h == 0 {
        return None;
    }

    let content_rect = Rect::new(body_area.x, body_area.y, content_w, content_h);
    if x < content_rect.x
        || x >= content_rect.x.saturating_add(content_rect.width)
        || y < content_rect.y
        || y >= content_rect.y.saturating_add(content_rect.height)
    {
        return None;
    }

    let effective = pane.with_window_size(content_h as usize, content_w as usize);
    let visual_row = effective
        .visible_range()
        .0
        .saturating_add((y.saturating_sub(content_rect.y)) as usize);
    visual_row_to_table_row(&flat_rows, visual_row)
}

pub fn table_column_index_from_point(
    area: Rect,
    state: &TableViewState,
    border: &BorderStyle,
    x: u16,
    y: u16,
) -> Option<usize> {
    let flat_rows = flat_table_rows(state);
    let Some(content) = table_content_area(area, state, border) else {
        return None;
    };
    let Some(body_area) = table_body_area(content) else {
        return None;
    };
    let pane = table_scroll_pane_state(state, &flat_rows)
        .with_window_size(body_area.height as usize, body_area.width as usize);
    let rects = compute_scrollbar_rects(body_area, &pane);
    let content_w = rects
        .vertical
        .map(|v| v.x.saturating_sub(body_area.x))
        .unwrap_or(body_area.width);
    let content_h = rects
        .horizontal
        .map(|h| h.y.saturating_sub(body_area.y))
        .unwrap_or(body_area.height);
    if content_w == 0 || content_h == 0 {
        return None;
    }

    let content_rect = Rect::new(body_area.x, body_area.y, content_w, content_h);
    if x < content_rect.x
        || x >= content_rect.x.saturating_add(content_rect.width)
        || y < content_rect.y
        || y >= content_rect.y.saturating_add(content_rect.height)
    {
        return None;
    }

    let effective = pane.with_window_size(content_h as usize, content_w as usize);
    let absolute_x = effective
        .visible_x_range()
        .0
        .saturating_add(x.saturating_sub(content_rect.x) as usize);
    table_column_at_x(state, absolute_x)
}

fn render_table_header(
    frame: &mut Frame<'_>,
    state: &TableViewState,
    visuals: &ComponentVisuals,
    header_area: Rect,
    x_range: (usize, usize),
    theme: &Theme,
    rendered_header_checkbox: &RefCell<Option<Rect>>,
    rendered_filter_glyphs: &RefCell<Vec<(usize, Rect)>>,
) {
    if header_area.width == 0 || header_area.height == 0 {
        return;
    }
    let header_style = state.header_style.add_modifier(Modifier::BOLD);
    frame.render_widget(Paragraph::new("").style(header_style), header_area);
    if state.underline_header_row {
        frame.render_widget(
            Paragraph::new(" ".repeat(header_area.width as usize))
                .style(header_style.add_modifier(Modifier::UNDERLINED)),
            header_area,
        );
    }
    render_columns(
        frame,
        header_area,
        state,
        visuals,
        x_range,
        &state.columns,
        None,
        state.column_separator,
        if state.underline_header_row {
            header_style.add_modifier(Modifier::UNDERLINED)
        } else {
            header_style
        },
        false,
        None,
        rendered_header_checkbox,
        &mut Vec::new(),
        &mut Vec::new(),
    );
    render_sort_indicators(
        frame.buffer_mut(),
        header_area,
        state,
        x_range,
        theme,
        state.underline_header_row,
        rendered_filter_glyphs,
    );
}

fn render_table_row(
    frame: &mut Frame<'_>,
    state: &TableViewState,
    visuals: &ComponentVisuals,
    row: &FlatTableRow,
    row_area: Rect,
    x_range: (usize, usize),
    row_style: Style,
    checkbox_hits: &mut Vec<(String, Rect)>,
    toggle_hits: &mut Vec<(String, Rect)>,
) {
    render_columns(
        frame,
        row_area,
        state,
        visuals,
        x_range,
        &state.columns,
        Some(&row.cells),
        state.column_separator,
        row_style,
        true,
        Some(row),
        &RefCell::new(None),
        checkbox_hits,
        toggle_hits,
    );
}

fn render_columns(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &TableViewState,
    visuals: &ComponentVisuals,
    x_range: (usize, usize),
    columns: &[TableColumn],
    cells: Option<&[TableCell]>,
    separator: Option<char>,
    base_style: Style,
    render_components: bool,
    row: Option<&FlatTableRow>,
    rendered_header_checkbox: &RefCell<Option<Rect>>,
    checkbox_hits: &mut Vec<(String, Rect)>,
    toggle_hits: &mut Vec<(String, Rect)>,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let row_width = total_row_width(columns, separator);
    let mut row_buffer = Buffer::empty(Rect::new(0, 0, row_width, area.height));
    if base_style != Style::default() {
        row_buffer.set_style(Rect::new(0, 0, row_width, area.height), base_style);
    }
    let sep_width = usize::from(separator.is_some());
    let viewport_start = x_range.0;
    let viewport_end = x_range.1;
    let mut virtual_x = 0usize;
    if cells.is_none() {
        *rendered_header_checkbox.borrow_mut() = None;
    }

    for (index, column) in columns.iter().enumerate() {
        let cell_width = column.width as usize;
        let cell_start = virtual_x;
        let cell_end = cell_start.saturating_add(cell_width);

        let cell_area = Rect::new(cell_start as u16, 0, column.width, area.height);
        let mut local_x = 0usize;
        if index == 0 {
            if cells.is_none() && state.row_checkboxes {
                let glyph = if !state.selected_rows.is_empty()
                    && state.selected_rows.len() == count_table_rows(&state.rows)
                {
                    visuals
                        .text(VIS_CHECKBOX_CHECKED_GLYPH)
                        .unwrap_or("\u{2611}")
                } else {
                    visuals
                        .text(VIS_CHECKBOX_UNCHECKED_GLYPH)
                        .unwrap_or("\u{2610}")
                };
                let mut glyph_style = base_style;
                if state.underline_header_row {
                    glyph_style = glyph_style.add_modifier(Modifier::UNDERLINED);
                }
                let slot_start = local_x;
                local_x = local_x.saturating_add(TABLE_CHECKBOX_SLOT_WIDTH.min(cell_width));
                let centered_start = slot_start.saturating_add(
                    TABLE_CHECKBOX_SLOT_WIDTH.saturating_sub(screen_width(glyph)) / 2,
                );
                let _ = render_prefix_to_buffer(
                    &mut row_buffer,
                    glyph,
                    glyph_style,
                    cell_area,
                    centered_start,
                );
                if let Some(rect) = visible_cell_rect(
                    area,
                    x_range,
                    cell_start.saturating_add(centered_start),
                    screen_width(glyph),
                ) {
                    *rendered_header_checkbox.borrow_mut() = Some(rect);
                }
            } else if let Some(row) = row {
                if state.row_checkboxes {
                    let glyph = if state.selected_rows.contains(&row.id) {
                        visuals
                            .text(VIS_CHECKBOX_CHECKED_GLYPH)
                            .unwrap_or("\u{2611}")
                    } else {
                        visuals
                            .text(VIS_CHECKBOX_UNCHECKED_GLYPH)
                            .unwrap_or("\u{2610}")
                    };
                    let glyph_width = screen_width(glyph);
                    let glyph_style = merged_prefix_style(
                        visuals.style(VIS_CHECKBOX_GLYPH_STYLE).unwrap_or_default(),
                        base_style,
                    );
                    let slot_start = local_x;
                    local_x = local_x.saturating_add(TABLE_CHECKBOX_SLOT_WIDTH.min(cell_width));
                    let centered_start = slot_start
                        .saturating_add(TABLE_CHECKBOX_SLOT_WIDTH.saturating_sub(glyph_width) / 2);
                    let _ = render_prefix_to_buffer(
                        &mut row_buffer,
                        glyph,
                        glyph_style,
                        cell_area,
                        centered_start,
                    );
                    if let Some(rect) = visible_cell_rect(
                        area,
                        x_range,
                        cell_start.saturating_add(centered_start),
                        glyph_width,
                    ) {
                        checkbox_hits.push((row.id.clone(), rect));
                    }
                }
                if state.tree_rows {
                    let indent = "  ".repeat(row.depth);
                    let toggle_style = merged_toggle_style(
                        visuals.style(VIS_TREE_TOGGLE_STYLE).unwrap_or_default(),
                        base_style,
                    );
                    local_x = render_prefix_to_buffer(
                        &mut row_buffer,
                        &indent,
                        base_style,
                        cell_area,
                        local_x,
                    );
                    let toggle = if row.can_expand {
                        if row.expanded {
                            visuals.text(VIS_TREE_GLYPH_EXPANDED).unwrap_or("\u{25BE}")
                        } else {
                            visuals.text(VIS_TREE_GLYPH_COLLAPSED).unwrap_or("\u{25B8}")
                        }
                    } else {
                        " "
                    };
                    let toggle_width = screen_width(toggle);
                    local_x = render_prefix_to_buffer(
                        &mut row_buffer,
                        toggle,
                        toggle_style,
                        cell_area,
                        local_x,
                    );
                    local_x = render_prefix_to_buffer(
                        &mut row_buffer,
                        " ",
                        toggle_style,
                        cell_area,
                        local_x,
                    );
                    if row.can_expand {
                        let toggle_start = cell_start
                            .saturating_add(if state.row_checkboxes {
                                screen_width(
                                    visuals
                                        .text(VIS_CHECKBOX_CHECKED_GLYPH)
                                        .unwrap_or("\u{2611}"),
                                ) + 1
                            } else {
                                0
                            })
                            .saturating_add(screen_width(&indent));
                        if let Some(rect) =
                            visible_cell_rect(area, x_range, toggle_start, toggle_width)
                        {
                            toggle_hits.push((row.id.clone(), rect));
                        }
                    }
                }
            }
        }
        if let Some(cells) = cells {
            match cells.get(index) {
                Some(cell) if cell.display_text().is_some() => {
                    let effective_style = cell
                        .cell_style()
                        .map(|s| base_style.patch(s))
                        .unwrap_or(base_style);
                    render_text_cell_to_buffer(
                        &mut row_buffer,
                        cell.display_text().unwrap_or(""),
                        column,
                        cell_area,
                        local_x,
                        effective_style,
                    );
                }
                Some(TableCell::Component(component)) if render_components => {
                    let width = column.width.saturating_sub(local_x as u16);
                    if width > 0 {
                        let shifted_area = Rect::new(
                            cell_area.x.saturating_add(local_x as u16),
                            cell_area.y,
                            width,
                            cell_area.height,
                        );
                        component
                            .borrow()
                            .render_buffer(shifted_area, &mut row_buffer);
                    }
                }
                _ => {}
            }
        } else {
            let header_alignment = column.header_alignment.unwrap_or(column.alignment);
            render_text_cell_to_buffer_aligned(
                &mut row_buffer,
                &column.header,
                header_alignment,
                cell_area,
                local_x,
                base_style,
            );
        }

        virtual_x = cell_end;
        if separator.is_some() && index + 1 < columns.len() {
            let sep_area = Rect::new(virtual_x as u16, 0, 1, area.height);
            let sep_line = Line::from(Span::styled(
                separator.unwrap().to_string(),
                base_style.fg(Color::Indexed(235)),
            ));
            Paragraph::new(sep_line).render(sep_area, &mut row_buffer);
            virtual_x = virtual_x.saturating_add(sep_width);
        }
    }

    blit_row_slice(
        frame.buffer_mut(),
        area,
        &row_buffer,
        viewport_start,
        viewport_end,
    );
}

fn render_text_cell_to_buffer(
    buf: &mut Buffer,
    text: &str,
    column: &TableColumn,
    area: Rect,
    local_x: usize,
    style: Style,
) {
    render_text_cell_to_buffer_aligned(buf, text, column.alignment, area, local_x, style);
}

fn render_text_cell_to_buffer_aligned(
    buf: &mut Buffer,
    text: &str,
    alignment: TableColumnAlignment,
    area: Rect,
    local_x: usize,
    style: Style,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    if local_x >= area.width as usize {
        return;
    }

    let available_width = area.width as usize - local_x;
    let cell = match alignment {
        TableColumnAlignment::Center => fit_cell_center(text, available_width),
        TableColumnAlignment::Auto => fit_cell(text, available_width, is_numeric_like(text)),
        TableColumnAlignment::Left => fit_cell(text, available_width, false),
        TableColumnAlignment::Right => fit_cell(text, available_width, true),
    };
    let visible = slice_display(&cell, 0, available_width);
    let widget = Paragraph::new(visible).style(style);
    widget.render(
        Rect::new(
            area.x.saturating_add(local_x as u16),
            area.y,
            available_width as u16,
            area.height,
        ),
        buf,
    );
}

fn column_virtual_ranges(columns: &[TableColumn], separator: Option<char>) -> Vec<(usize, usize)> {
    let sep = usize::from(separator.is_some());
    let mut x = 0usize;
    columns
        .iter()
        .enumerate()
        .map(|(i, col)| {
            let start = x;
            let end = x + col.width as usize;
            x = end + if i + 1 < columns.len() { sep } else { 0 };
            (start, end)
        })
        .collect()
}

fn render_sort_indicators(
    buf: &mut Buffer,
    header_area: Rect,
    state: &TableViewState,
    x_range: (usize, usize),
    theme: &Theme,
    underline: bool,
    filter_glyph_hits: &RefCell<Vec<(usize, Rect)>>,
) {
    let glyph_none = theme.text_or_default(THEME_TABLE_SORT_NONE, "\u{2195}");
    let glyph_asc = theme.text_or_default(THEME_TABLE_SORT_ASC, "\u{2191}");
    let glyph_desc = theme.text_or_default(THEME_TABLE_SORT_DESC, "\u{2193}");
    let glyph_filter_inactive = theme.text_or_default(THEME_TABLE_FILTER_INACTIVE, "\u{2262}");
    let glyph_filter_active = theme.text_or_default(THEME_TABLE_FILTER_ACTIVE, "\u{2261}");
    let ranges = column_virtual_ranges(&state.columns, state.column_separator);
    let underline_mod = if underline {
        Modifier::UNDERLINED
    } else {
        Modifier::empty()
    };
    let mut new_hits: Vec<(usize, Rect)> = Vec::new();

    for (col_idx, column) in state.columns.iter().enumerate() {
        let (_, col_end) = ranges[col_idx];

        if column.filterable && column.width >= 2 {
            // Filterable: show ONLY the filter icon at col_end-1, no sort glyph.
            // Style matches the rest of the header (plain header_style) in both states.
            // The glyph change (⛉→⛊) distinguishes inactive vs active.
            let has_active_filter = state
                .column_filter_values
                .get(col_idx)
                .and_then(|f| f.as_ref())
                .is_some();
            let filter_glyph = if has_active_filter {
                &glyph_filter_active
            } else {
                &glyph_filter_inactive
            };
            let filter_vx = col_end.saturating_sub(1);
            if filter_vx >= x_range.0 && filter_vx < x_range.1 {
                let screen_x = header_area.x.saturating_add((filter_vx - x_range.0) as u16);
                if screen_x < header_area.x.saturating_add(header_area.width) {
                    if let Some(cell) = buf.cell_mut((screen_x, header_area.y)) {
                        cell.set_symbol(filter_glyph.as_str());
                        cell.set_style(state.header_style.add_modifier(underline_mod));
                    }
                    new_hits.push((col_idx, Rect::new(screen_x, header_area.y, 1, 1)));
                }
            }
        } else if column.show_sort && column.width >= 3 {
            let glyph = if state.sort_column == Some(col_idx) {
                match state.sort_order {
                    SortOrder::Ascending => &glyph_asc,
                    SortOrder::Descending => &glyph_desc,
                    SortOrder::None => &glyph_none,
                }
            } else {
                &glyph_none
            };
            let space_vx = col_end.saturating_sub(2);
            let glyph_vx = col_end.saturating_sub(1);
            for (vx, sym) in [(space_vx, " "), (glyph_vx, glyph.as_str())] {
                if vx < x_range.0 || vx >= x_range.1 {
                    continue;
                }
                let screen_x = header_area.x.saturating_add((vx - x_range.0) as u16);
                if screen_x >= header_area.x.saturating_add(header_area.width) {
                    continue;
                }
                if let Some(cell) = buf.cell_mut((screen_x, header_area.y)) {
                    cell.set_symbol(sym);
                    cell.set_style(state.header_style.add_modifier(underline_mod));
                }
            }
        }
    }
    *filter_glyph_hits.borrow_mut() = new_hits;
}

fn render_filter_popup(
    frame: &mut Frame<'_>,
    popup: &TableFilterPopup,
    area: Rect,
    theme: &Theme,
    col_header: &str,
) {
    use ratatui::widgets::Clear;
    frame.render_widget(Clear, area);

    let border_fg = theme.fgbg_or_default(THEME_BORDER).fg;
    let bg = popup.text_style.bg.unwrap_or(Color::Reset);
    let border = BorderStyle::new()
        .with_border_type(BorderType::Rounded)
        .with_title(col_header)
        .with_style(Style::default().fg(border_fg).bg(bg));
    let _ = border.render(frame, area);
    let Some(content) = border.content_area(area) else {
        return;
    };
    if content.height < 3 {
        return;
    }

    let w = content.width as usize;

    // Row 0: sort row — Tab key (or click) cycles sort order
    let sort_label = match popup.sort_order {
        SortOrder::None => "Sort: \u{2195} None   [Tab]",
        SortOrder::Ascending => "Sort: \u{2191} A\u{2192}Z   [Tab]",
        SortOrder::Descending => "Sort: \u{2193} Z\u{2192}A   [Tab]",
    };
    let sort_text = clip_to_width(sort_label, w);
    frame.render_widget(
        Paragraph::new(sort_text).style(popup.text_style),
        Rect::new(content.x, content.y, content.width, 1),
    );

    // Row 1: search row
    let search_display = format!("> {}_", popup.search);
    let search_clipped = clip_to_width(&search_display, w);
    frame.render_widget(
        Paragraph::new(search_clipped).style(popup.text_style.add_modifier(Modifier::BOLD)),
        Rect::new(content.x, content.y + 1, content.width, 1),
    );

    // Rows 2+: checkbox list
    let list_area = Rect::new(
        content.x,
        content.y + 2,
        content.width,
        content.height.saturating_sub(2),
    );
    let max_visible = list_area.height as usize;
    let total_list_items = popup.visible_values.len() + 1; // +1 for "Select All"

    for screen_row in 0..max_visible {
        let list_idx = popup.scroll + screen_row;
        if list_idx >= total_list_items {
            break;
        }

        let row_y = list_area.y + screen_row as u16;
        let is_highlighted = list_idx == popup.highlighted;
        let row_style = if is_highlighted {
            popup.highlight_style
        } else {
            popup.text_style
        };

        frame.render_widget(
            Paragraph::new("").style(row_style),
            Rect::new(list_area.x, row_y, list_area.width, 1),
        );

        let (checked, label) = if list_idx == 0 {
            (popup.all_checked(), "(Select All)".to_string())
        } else {
            let val = &popup.visible_values[list_idx - 1];
            (popup.checked.contains(val.as_str()), val.clone())
        };

        let check_glyph = if checked {
            &popup.checked_glyph
        } else {
            &popup.unchecked_glyph
        };
        let glyph_style = if is_highlighted {
            popup.highlight_style
        } else {
            popup.check_style
        };
        let label_clipped = clip_to_width(
            &label,
            w.saturating_sub(screen_width(check_glyph.as_str()) + 1),
        );
        let line = ratatui::text::Line::from(vec![
            Span::styled(check_glyph.clone(), glyph_style),
            Span::styled(format!(" {label_clipped}"), row_style),
        ]);
        frame.render_widget(
            Paragraph::new(line),
            Rect::new(list_area.x, row_y, list_area.width, 1),
        );
    }
}

fn total_row_width(columns: &[TableColumn], separator: Option<char>) -> u16 {
    let columns_width = columns
        .iter()
        .map(|column| column.width)
        .fold(0u16, u16::saturating_add);
    let separator_count = if separator.is_some() {
        columns.len().saturating_sub(1) as u16
    } else {
        0
    };
    columns_width.saturating_add(separator_count)
}

fn render_prefix_to_buffer(
    buf: &mut Buffer,
    text: &str,
    style: Style,
    area: Rect,
    local_x: usize,
) -> usize {
    if area.width == 0 || area.height == 0 || local_x >= area.width as usize {
        return local_x;
    }
    let visible = slice_display(text, 0, area.width as usize - local_x);
    let width = screen_width(&visible);
    if width == 0 {
        return local_x;
    }
    Paragraph::new(visible).style(style).render(
        Rect::new(
            area.x.saturating_add(local_x as u16),
            area.y,
            (area.width as usize - local_x).min(width) as u16,
            area.height,
        ),
        buf,
    );
    local_x.saturating_add(width)
}

fn merged_prefix_style(prefix_style: Style, row_style: Style) -> Style {
    let mut merged = prefix_style;
    if row_style.bg.is_some() {
        merged = merged.bg(row_style.bg.unwrap());
    }
    merged
}

fn merged_toggle_style(toggle_style: Style, row_style: Style) -> Style {
    let mut merged = merged_prefix_style(toggle_style, row_style);
    if row_style.bg.is_some() && row_style.fg.is_some() {
        merged = merged.fg(row_style.fg.unwrap());
    }
    merged
}

fn visible_cell_rect(
    viewport_area: Rect,
    x_range: (usize, usize),
    cell_start: usize,
    width: usize,
) -> Option<Rect> {
    let viewport_start = x_range.0;
    let viewport_end = x_range.1;
    let cell_end = cell_start.saturating_add(width);
    if cell_end <= viewport_start || cell_start >= viewport_end || width == 0 {
        return None;
    }
    let visible_start = cell_start.saturating_sub(viewport_start);
    let visible_end = cell_end.min(viewport_end).saturating_sub(viewport_start);
    let visible_width = visible_end.saturating_sub(visible_start);
    if visible_width == 0 || visible_start >= viewport_area.width as usize {
        return None;
    }
    Some(Rect::new(
        viewport_area.x.saturating_add(visible_start as u16),
        viewport_area.y,
        visible_width.min(viewport_area.width as usize) as u16,
        viewport_area.height,
    ))
}

fn blit_row_slice(
    target: &mut Buffer,
    target_area: Rect,
    row_buffer: &Buffer,
    viewport_start: usize,
    viewport_end: usize,
) {
    let slice_width = viewport_end.saturating_sub(viewport_start);
    for local_y in 0..target_area.height {
        for local_x in 0..slice_width.min(target_area.width as usize) {
            let src_x = viewport_start.saturating_add(local_x) as u16;
            let src_y = local_y;
            let dst_x = target_area.x.saturating_add(local_x as u16);
            let dst_y = target_area.y.saturating_add(local_y);
            if let Some(cell) = row_buffer.cell((src_x, src_y)).cloned()
                && let Some(dst) = target.cell_mut((dst_x, dst_y))
            {
                *dst = cell;
            }
        }
    }
}

fn table_content_area(area: Rect, state: &TableViewState, border: &BorderStyle) -> Option<Rect> {
    let outer = inset_rect(area, state.padding.margin);
    if outer.width == 0 || outer.height == 0 {
        return None;
    }
    let content = inset_rect(border.content_area(outer)?, state.padding.padding);
    if content.width == 0 || content.height == 0 {
        None
    } else {
        Some(content)
    }
}

fn table_body_area(content: Rect) -> Option<Rect> {
    if content.width == 0 || content.height <= 1 {
        None
    } else {
        Some(Rect::new(
            content.x,
            content.y.saturating_add(1),
            content.width,
            content.height.saturating_sub(1),
        ))
    }
}

fn table_scroll_pane_state(state: &TableViewState, flat_rows: &[FlatTableRow]) -> ScrollPaneState {
    let separator_count = state.columns.len().saturating_sub(1);
    let total_cols = state
        .columns
        .iter()
        .map(|c| c.width as usize)
        .sum::<usize>()
        + separator_count;
    ScrollPaneState {
        offset: state.scroll,
        total_items: total_visual_rows(flat_rows),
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

fn row_heights(rows: &[FlatTableRow]) -> Vec<usize> {
    rows.iter()
        .map(|row| {
            row.cells
                .iter()
                .map(|cell| cell_height(Some(cell)))
                .max()
                .unwrap_or(1)
        })
        .collect()
}

fn total_visual_rows(rows: &[FlatTableRow]) -> usize {
    row_heights(rows).into_iter().sum()
}

fn row_visual_offset(row_heights: &[usize], row_index: usize) -> usize {
    row_heights.iter().take(row_index).sum()
}

fn visual_row_to_table_row(rows: &[FlatTableRow], visual_row: usize) -> Option<usize> {
    let mut offset = 0usize;
    for (index, height) in row_heights(rows).into_iter().enumerate() {
        if visual_row < offset.saturating_add(height) {
            return Some(index);
        }
        offset = offset.saturating_add(height);
    }
    None
}

fn cell_height(cell: Option<&TableCell>) -> usize {
    match cell {
        Some(TableCell::Text(_))
        | Some(TableCell::StyledText { .. })
        | Some(TableCell::TextWithTooltip { .. })
        | None => 1,
        Some(TableCell::Component(component)) => {
            component.borrow().size_hint().preferred.height.max(1) as usize
        }
    }
}

fn table_column_at_x(state: &TableViewState, x: usize) -> Option<usize> {
    let mut cursor = 0usize;
    for (index, column) in state.columns.iter().enumerate() {
        let start = cursor;
        let end = start.saturating_add(column.width as usize);
        if x >= start && x < end {
            return Some(index);
        }
        cursor = end;
        if state.column_separator.is_some() {
            if x == cursor {
                return Some(index);
            }
            cursor = cursor.saturating_add(1);
        }
    }
    None
}

fn flatten_table_rows(rows: &[TableRow], depth: usize, flat: &mut Vec<FlatTableRow>) {
    for row in rows {
        flat.push(FlatTableRow {
            id: row.id.clone(),
            depth,
            cells: row.cells.clone(),
            expanded: row.expanded,
            can_expand: row.can_expand(),
        });
        if row.expanded {
            flatten_table_rows(&row.children, depth + 1, flat);
        }
    }
}

fn flat_table_rows(state: &TableViewState) -> Vec<FlatTableRow> {
    let mut flat = Vec::new();
    flatten_table_rows(&state.rows, 0, &mut flat);
    flat
}

fn collect_row_ids(rows: &[TableRow], ids: &mut Vec<String>) {
    for row in rows {
        ids.push(row.id.clone());
        collect_row_ids(&row.children, ids);
    }
}

fn count_table_rows(rows: &[TableRow]) -> usize {
    let mut ids = Vec::new();
    collect_row_ids(rows, &mut ids);
    ids.len()
}

fn find_table_row_mut<'a>(rows: &'a mut [TableRow], row_id: &str) -> Option<&'a mut TableRow> {
    for row in rows {
        if row.id == row_id {
            return Some(row);
        }
        if let Some(found) = find_table_row_mut(&mut row.children, row_id) {
            return Some(found);
        }
    }
    None
}

fn point_in_rect(x: u16, y: u16, rect: Rect) -> bool {
    x >= rect.x
        && x < rect.x.saturating_add(rect.width)
        && y >= rect.y
        && y < rect.y.saturating_add(rect.height)
}

impl<Id: Clone + Eq + Hash + 'static> TableView<Id> {
    fn apply_theme_to_self(&mut self, theme: Theme) {
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        self.state.body_style = Style::default().fg(normal.fg).bg(normal.bg);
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
        if !self.border_type_override {
            self.chrome
                .set_visual(self.chrome.visual().clone().with_border_type(
                    BorderType::from_theme_value(
                        &theme.text_or_default(THEME_BORDER_TYPE, "rounded"),
                    ),
                ));
        }
        self.state.header_style = Style::default()
            .fg(theme.fgbg_or_default(THEME_PRIMARY).bg)
            .bg(normal.bg);
        self.visuals.set_text(
            VIS_CHECKBOX_CHECKED_GLYPH,
            theme
                .resolve_text("system.checkbox.glyph.selected.glyph")
                .unwrap_or_else(|| "\u{2611}".to_string()),
        );
        self.visuals.set_text(
            VIS_CHECKBOX_UNCHECKED_GLYPH,
            theme
                .resolve_text("system.checkbox.glyph.default.glyph")
                .unwrap_or_else(|| "\u{2610}".to_string()),
        );
        self.visuals.set_style(
            VIS_CHECKBOX_GLYPH_STYLE,
            Style::default()
                .fg(theme
                    .resolve_color("system.checkbox.glyph.default.fg")
                    .unwrap_or(Color::Gray))
                .bg(theme
                    .resolve_color("system.checkbox.glyph.default.bg")
                    .unwrap_or(Color::Rgb(32, 32, 32))),
        );
        self.visuals.set_style(
            VIS_TREE_TOGGLE_STYLE,
            Style::default().fg(self.state.header_style.fg.unwrap_or(Color::White)),
        );
        self.visuals.set_text(
            VIS_TREE_GLYPH_EXPANDED,
            theme.text_or_default("system.tree.expanded.glyph", "\u{25BE}"),
        );
        self.visuals.set_text(
            VIS_TREE_GLYPH_COLLAPSED,
            theme.text_or_default("system.tree.collapsed.glyph", "\u{25B8}"),
        );
        let selected = theme.fgbg_or_default("system.table.selected");
        self.state.selected_row_style = Style::default().fg(selected.fg).bg(selected.bg);
        let hovered = theme.fgbg_or_default("system.table.highlighted");
        self.state.hovered_row_style = Style::default().fg(hovered.fg).bg(hovered.bg);
    }
}

fn fit_cell(s: &str, width: usize, right_aligned: bool) -> String {
    let clipped = clip_to_width(s, width);
    let pad = " ".repeat(width.saturating_sub(screen_width(&clipped)));
    if right_aligned {
        format!("{pad}{clipped}")
    } else {
        format!("{clipped}{pad}")
    }
}

fn fit_cell_center(s: &str, width: usize) -> String {
    let clipped = clip_to_width(s, width);
    let used = screen_width(&clipped);
    let total_pad = width.saturating_sub(used);
    let left_pad = total_pad / 2;
    let right_pad = total_pad - left_pad;
    format!(
        "{}{}{}",
        " ".repeat(left_pad),
        clipped,
        " ".repeat(right_pad)
    )
}

fn slice_display(s: &str, start: usize, width: usize) -> String {
    s.chars().skip(start).take(width).collect()
}

fn is_numeric_like(s: &str) -> bool {
    let t = s.trim();
    if t.is_empty() {
        return false;
    }
    let no_pct = t.strip_suffix('%').unwrap_or(t);
    let cleaned = no_pct.replace([',', '$', '_'], "");
    if cleaned.contains('/') || cleaned == "-" {
        return false;
    }
    cleaned.parse::<f64>().is_ok()
}

fn compose_title_line(left: &str, right: &str, width: usize) -> String {
    let left_len = screen_width(left);
    let right_len = screen_width(right);
    if width <= left_len + 1 + right_len {
        return format!("{left} {right}");
    }
    let gap = width - left_len - right_len;
    format!("{left}{}{right}", "\u{2500}".repeat(gap))
}
