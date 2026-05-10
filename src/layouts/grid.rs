use std::hash::Hash;

use ratatui::layout::Rect;

use crate::traits::{ComponentSize, SizeHint};

use super::{Layout, LayoutItem};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridCell {
    pub row: usize,
    pub column: usize,
    pub row_span: usize,
    pub column_span: usize,
}

impl GridCell {
    pub fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            row_span: 1,
            column_span: 1,
        }
    }

    pub fn with_row_span(mut self, row_span: usize) -> Self {
        self.row_span = row_span.max(1);
        self
    }

    pub fn with_column_span(mut self, column_span: usize) -> Self {
        self.column_span = column_span.max(1);
        self
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GridLayout<Id: Clone + Eq + Hash> {
    pub rows: usize,
    pub columns: usize,
    pub gap_x: u16,
    pub gap_y: u16,
    placements: Vec<(Id, GridCell)>,
}

impl<Id: Clone + Eq + Hash> GridLayout<Id> {
    pub fn new(rows: usize, columns: usize) -> Self {
        Self {
            rows: rows.max(1),
            columns: columns.max(1),
            gap_x: 1,
            gap_y: 1,
            placements: Vec::new(),
        }
    }

    pub fn with_gap_x(mut self, gap_x: u16) -> Self {
        self.gap_x = gap_x;
        self
    }

    pub fn with_gap_y(mut self, gap_y: u16) -> Self {
        self.gap_y = gap_y;
        self
    }

    pub fn place(mut self, id: Id, cell: GridCell) -> Self {
        self.set_cell(id, cell);
        self
    }

    pub fn set_cell(&mut self, id: Id, cell: GridCell) {
        self.placements.retain(|(placed, _)| placed != &id);
        self.placements
            .push((id, clamp_cell(cell, self.rows, self.columns)));
    }

    pub fn sync_children(&mut self, child_ids: Vec<Id>) {
        self.placements
            .retain(|(id, _)| child_ids.iter().any(|child_id| child_id == id));
        for child_id in child_ids {
            self.add_child(&child_id);
        }
    }

    pub fn add_child(&mut self, id: &Id) {
        if self.placements.iter().any(|(placed, _)| placed == id) {
            return;
        }
        let occupied = occupied_cells(&self.placements, self.rows, self.columns);
        if let Some(cell) = next_auto_cell(&occupied, self.rows, self.columns) {
            self.placements.push((id.clone(), cell));
        }
    }

    pub fn remove_child(&mut self, id: &Id) {
        self.placements.retain(|(placed, _)| placed != id);
    }

    pub fn replace_child(&mut self, old_id: &Id, new_id: &Id) {
        if let Some((placed, _)) = self
            .placements
            .iter_mut()
            .find(|(placed, _)| placed == old_id)
        {
            *placed = new_id.clone();
        } else {
            self.add_child(new_id);
        }
    }

    pub fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)> {
        let placements = resolved_cells(children, &self.placements, self.rows, self.columns);
        let mut column_widths = vec![0u16; self.columns];
        let mut row_heights = vec![0u16; self.rows];

        for (item, cell) in children.iter().zip(placements.iter()) {
            let width_share = distribute_share(item.size_hint.preferred.width, cell.column_span);
            let height_share = distribute_share(item.size_hint.preferred.height, cell.row_span);
            for column in cell.column..(cell.column + cell.column_span).min(self.columns) {
                column_widths[column] = column_widths[column].max(width_share);
            }
            for row in cell.row..(cell.row + cell.row_span).min(self.rows) {
                row_heights[row] = row_heights[row].max(height_share);
            }
        }

        fit_axis(&mut column_widths, area.width, self.gap_x);
        fit_axis(&mut row_heights, area.height, self.gap_y);

        children
            .iter()
            .zip(placements.iter())
            .map(|(item, cell)| {
                let x = area
                    .x
                    .saturating_add(sum_axis(&column_widths[..cell.column], self.gap_x));
                let y = area
                    .y
                    .saturating_add(sum_axis(&row_heights[..cell.row], self.gap_y));
                let width = span_axis(
                    &column_widths,
                    cell.column,
                    cell.column_span
                        .min(self.columns.saturating_sub(cell.column)),
                    self.gap_x,
                );
                let height = span_axis(
                    &row_heights,
                    cell.row,
                    cell.row_span.min(self.rows.saturating_sub(cell.row)),
                    self.gap_y,
                );
                (item.id.clone(), Rect::new(x, y, width, height))
            })
            .collect()
    }

    pub fn preferred_size(&self, children: &[LayoutItem<Id>]) -> ComponentSize {
        self.aggregate_grid_sizes(children, |hint| hint.preferred)
    }

    fn aggregate_grid_sizes(
        &self,
        children: &[LayoutItem<Id>],
        size_of: impl Fn(&SizeHint) -> ComponentSize,
    ) -> ComponentSize {
        let placements = resolved_cells(children, &self.placements, self.rows, self.columns);
        let mut column_widths = vec![0u16; self.columns];
        let mut row_heights = vec![0u16; self.rows];

        for (item, cell) in children.iter().zip(placements.iter()) {
            let s = size_of(&item.size_hint);
            let width_share = distribute_share(s.width, cell.column_span);
            let height_share = distribute_share(s.height, cell.row_span);
            for column in cell.column..(cell.column + cell.column_span).min(self.columns) {
                column_widths[column] = column_widths[column].max(width_share);
            }
            for row in cell.row..(cell.row + cell.row_span).min(self.rows) {
                row_heights[row] = row_heights[row].max(height_share);
            }
        }

        ComponentSize::new(
            sum_axis(&column_widths, self.gap_x),
            sum_axis(&row_heights, self.gap_y),
        )
    }
}

impl<Id: Clone + Eq + Hash + 'static> Layout<Id> for GridLayout<Id> {
    fn add_child(&mut self, id: &Id) {
        Self::add_child(self, id);
    }

    fn remove_child(&mut self, id: &Id) {
        Self::remove_child(self, id);
    }

    fn replace_child(&mut self, old_id: &Id, new_id: &Id) {
        Self::replace_child(self, old_id, new_id);
    }

    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)>
    where
        Id: Clone,
    {
        Self::child_areas(self, area, children)
    }

    fn content_size_hint(&self, children: &[LayoutItem<Id>]) -> SizeHint {
        SizeHint::new(
            self.aggregate_grid_sizes(children, |hint| hint.min),
            self.aggregate_grid_sizes(children, |hint| hint.preferred),
            None,
        )
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

fn resolved_cells<Id: Clone + Eq + Hash>(
    children: &[LayoutItem<Id>],
    placements: &[(Id, GridCell)],
    rows: usize,
    columns: usize,
) -> Vec<GridCell> {
    let mut occupied = vec![false; rows * columns];
    let mut resolved = Vec::with_capacity(children.len());

    for item in children {
        let cell = placements
            .iter()
            .find(|(id, _)| id == &item.id)
            .map(|(_, cell)| *cell)
            .or_else(|| next_auto_cell(&occupied, rows, columns))
            .unwrap_or(GridCell::new(0, 0));
        let cell = clamp_cell(cell, rows, columns);
        mark_occupied(&mut occupied, cell, columns);
        resolved.push(cell);
    }

    resolved
}

fn occupied_cells<Id>(placements: &[(Id, GridCell)], rows: usize, columns: usize) -> Vec<bool> {
    let mut occupied = vec![false; rows * columns];
    for (_, cell) in placements {
        mark_occupied(&mut occupied, *cell, columns);
    }
    occupied
}

fn next_auto_cell(occupied: &[bool], rows: usize, columns: usize) -> Option<GridCell> {
    for row in 0..rows {
        for column in 0..columns {
            if !occupied[row * columns + column] {
                return Some(GridCell::new(row, column));
            }
        }
    }
    None
}

fn clamp_cell(cell: GridCell, rows: usize, columns: usize) -> GridCell {
    let row = cell.row.min(rows.saturating_sub(1));
    let column = cell.column.min(columns.saturating_sub(1));
    let row_span = cell.row_span.min(rows.saturating_sub(row)).max(1);
    let column_span = cell.column_span.min(columns.saturating_sub(column)).max(1);
    GridCell {
        row,
        column,
        row_span,
        column_span,
    }
}

fn mark_occupied(occupied: &mut [bool], cell: GridCell, columns: usize) {
    for row in cell.row..cell.row + cell.row_span {
        for column in cell.column..cell.column + cell.column_span {
            occupied[row * columns + column] = true;
        }
    }
}

fn distribute_share(total: u16, span: usize) -> u16 {
    if span <= 1 {
        return total.max(1);
    }
    total.saturating_add(span as u16 - 1) / span as u16
}

fn sum_axis(values: &[u16], gap: u16) -> u16 {
    let total = values.iter().copied().fold(0u16, u16::saturating_add);
    if values.is_empty() {
        total
    } else {
        total.saturating_add(gap.saturating_mul(values.len().saturating_sub(1) as u16))
    }
}

fn span_axis(values: &[u16], start: usize, span: usize, gap: u16) -> u16 {
    let end = (start + span).min(values.len());
    let count = end.saturating_sub(start);
    if count == 0 {
        return 0;
    }
    values[start..end]
        .iter()
        .copied()
        .fold(0u16, u16::saturating_add)
        .saturating_add(gap.saturating_mul(count.saturating_sub(1) as u16))
}

fn fit_axis(values: &mut [u16], available: u16, gap: u16) {
    if values.is_empty() {
        return;
    }

    let min_total = gap.saturating_mul(values.len().saturating_sub(1) as u16);
    if available <= min_total {
        for value in values {
            *value = 0;
        }
        return;
    }

    let mut total = sum_axis(values, gap);
    while total > available {
        let Some((index, _)) = values.iter().enumerate().max_by_key(|(_, value)| **value) else {
            break;
        };
        if values[index] == 0 {
            break;
        }
        values[index] = values[index].saturating_sub(1);
        total = sum_axis(values, gap);
    }
}
