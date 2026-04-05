mod border;
mod border_row;
mod flex;
mod flow;
mod grid;
mod split;
mod splitter;
use std::any::Any;
use std::hash::Hash;

use ratatui::layout::Rect;
use ratatui::buffer::Buffer;

use crate::traits::{ComponentSize, SizeHint};
use crate::traits::WidgetNode;
use crate::themes::Theme;

pub use self::border::{BorderLayout, BorderRegion};
pub use self::border_row::{BorderRowLayout, BorderRowRegion};
pub use self::flex::{FlexCross, FlexDirection, FlexJustify, FlexLayout};
pub use self::flow::FlowLayout;
pub use self::grid::{GridCell, GridLayout};
pub use self::split::{SplitDirection, SplitLayout};
pub use self::splitter::{splitter_hit_horizontal, splitter_hit_vertical};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayoutItem<Id> {
    pub id: Id,
    pub size_hint: SizeHint,
}

pub trait Layout<Id>: Any
where
    Id: Clone + Eq + Hash + 'static,
{
    fn add_child(&mut self, id: &Id);
    fn remove_child(&mut self, id: &Id);
    fn replace_child(&mut self, old_id: &Id, new_id: &Id) {
        self.remove_child(old_id);
        self.add_child(new_id);
    }
    fn child_areas(&self, area: Rect, children: &[LayoutItem<Id>]) -> Vec<(Id, Rect)>
    where
        Id: Clone;
    fn content_size_hint(&self, children: &[LayoutItem<Id>]) -> SizeHint;
    fn preferred_size(&self, children: &[LayoutItem<Id>]) -> ComponentSize {
        self.content_size_hint(children).preferred
    }
    fn mouse_down(
        &mut self,
        _area: Rect,
        _children: &[LayoutItem<Id>],
        _column: u16,
        _row: u16,
    ) -> bool {
        false
    }
    fn mouse_drag(
        &mut self,
        _area: Rect,
        _children: &[LayoutItem<Id>],
        _column: u16,
        _row: u16,
    ) -> bool {
        false
    }
    fn mouse_move(
        &mut self,
        _area: Rect,
        _children: &[LayoutItem<Id>],
        _column: u16,
        _row: u16,
    ) -> bool {
        false
    }
    fn mouse_up(
        &mut self,
        _area: Rect,
        _children: &[LayoutItem<Id>],
        _column: u16,
        _row: u16,
    ) -> bool {
        false
    }
    fn render_overlay(
        &self,
        _area: Rect,
        _children: &[LayoutItem<Id>],
        _widgets: &[&dyn WidgetNode<Id>],
        _buf: &mut Buffer,
        _theme: &Theme,
    ) {
    }
    fn take_children(&mut self) -> Vec<Box<dyn WidgetNode<Id>>> {
        Vec::new()
    }
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}
