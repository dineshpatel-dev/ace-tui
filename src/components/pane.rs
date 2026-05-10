use std::hash::Hash;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Block;

use crossterm::event::{KeyCode, KeyModifiers};

use crate::components::border::BorderPropagation::Local;
use crate::components::border::{
    BorderPreset, BorderPropagation, BorderStyle, BorderType, ComponentBorder,
};
use crate::components::button::Button;
use crate::components::checkbox::CheckBox;
use crate::components::drop_down_menu::DropDownMenu;
use crate::components::input::Input;
use crate::components::label::Label;
use crate::components::list_view::ListView;
use crate::components::progress_bar::ProgressBar;
use crate::components::radio_group::RadioGroup;
use crate::components::select_box::SelectBox;
use crate::components::select_multiple::SelectMultiple;
use crate::components::split_pane::SplitPane;
use crate::components::table_view::TableView;
use crate::components::toggle_switch::ToggleSwitch;
use crate::components::tree_view::TreeView;
use crate::layouts::{BorderRowRegion, FlowLayout, Layout, LayoutItem};
use crate::system::{EventBus, TooltipTarget};
use crate::themes::{
    THEME_BORDER, THEME_BORDER_FOCUS, THEME_BORDER_RESIZE, THEME_NORMAL, THEME_PANE_BORDER_TYPE,
    THEME_SPLIT_MANAGED, Theme,
};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, SetValue, SizeConstraint, SizeHint, ThemeBinding, Themed,
    UiRawEvent, Widget, WidgetNode,
};

/// Controls which axes a `Pane`'s border resize-corner indicator is active on.
///
/// The bottom-right corner character becomes ⅃ (U+2143) to signal that the
/// component can be resized.  Defaults to [`ResizeMode::None`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ResizeMode {
    /// Not resizable — no indicator shown.
    #[default]
    None,
    /// Resize horizontally (width) only.
    Horizontal,
    /// Resize vertically (height) only.
    Vertical,
    /// Resize both axes.
    Both,
}

struct PaneChild<Id: Clone + Eq + Hash> {
    widget: Box<dyn WidgetNode<Id>>,
}

type PaneActionHandler<Id> = Box<dyn FnMut(&mut Pane<Id>, &crate::traits::UiAction)>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FocusTarget {
    Top(usize),
    Body(usize),
    Bottom(usize),
}

pub struct Pane<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    border: ComponentBorder<Id>,
    foreground: Color,
    background: Color,
    layout: Box<dyn Layout<Id>>,
    children: Vec<PaneChild<Id>>,
    active_child: Option<FocusTarget>,
    show_focus: bool,
    focused: bool,
    size_constraint: SizeConstraint,
    theme_binding: ThemeBinding,
    inherited_border_type: Option<BorderType>,
    action_handlers: Vec<PaneActionHandler<Id>>,
    context_menu: Option<DropDownMenu<Id>>,
    resize_mode: ResizeMode,
    resize_hovered: bool,
    resize_drag_origin: Option<PaneResizeDrag>,
}

#[derive(Clone, Copy, Debug)]
struct PaneResizeDrag {
    column: u16,
    row: u16,
    width: u16,
    height: u16,
}

impl<Id: Clone + Eq + Hash + 'static> Pane<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            border: ComponentBorder::from_style(BorderStyle::from_preset(BorderPreset::None)),
            foreground: Color::White,
            background: Color::Black,
            layout: Box::new(FlowLayout::default()),
            children: Vec::new(),
            active_child: None,
            show_focus: true,
            focused: false,
            size_constraint: SizeConstraint::default(),
            theme_binding: ThemeBinding::default(),
            inherited_border_type: None,
            action_handlers: Vec::new(),
            context_menu: None,
            resize_mode: ResizeMode::None,
            resize_hovered: false,
            resize_drag_origin: None,
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.border.set_title(title);
        self
    }

    pub fn with_top_border_layout<L: Layout<usize> + 'static>(mut self, layout: L) -> Self {
        self.border.set_top_layout(layout);
        self
    }

    pub fn with_bottom_border_layout<L: Layout<usize> + 'static>(mut self, layout: L) -> Self {
        self.border.set_bottom_layout(layout);
        self
    }

    pub fn with_top_border_component<W: WidgetNode<Id> + 'static>(mut self, component: W) -> Self {
        self.border.add_top_component(component);
        self
    }

    pub fn with_top_border_component_at<W: WidgetNode<Id> + 'static>(
        mut self,
        region: BorderRowRegion,
        component: W,
    ) -> Self {
        self.border.add_top_component_at(region, component);
        self
    }

    pub fn with_bottom_border_component<W: WidgetNode<Id> + 'static>(
        mut self,
        component: W,
    ) -> Self {
        self.border.add_bottom_component(component);
        self
    }

    pub fn with_bottom_border_component_at<W: WidgetNode<Id> + 'static>(
        mut self,
        region: BorderRowRegion,
        component: W,
    ) -> Self {
        self.border.add_bottom_component_at(region, component);
        self
    }

    pub fn with_border(mut self, border: BorderStyle) -> Self {
        self.border.set_visual(border);
        self
    }

    pub fn with_border_type(
        mut self,
        border_type: BorderType,
        propagation: BorderPropagation,
    ) -> Self {
        match propagation {
            BorderPropagation::Local => {
                let next = self.border.visual().clone().with_border_type(border_type);
                self.border.set_visual(next);
                self.inherited_border_type = None;
            }
            BorderPropagation::Branch => {
                let next = self.border.visual().clone().with_border_type(border_type);
                self.border.set_visual(next);
                self.inherited_border_type = Some(border_type);
            }
            BorderPropagation::OnlyInherited => {
                self.inherited_border_type = Some(border_type);
            }
        }
        self
    }

    pub fn with_no_border(self) -> Self {
        self.with_border_type(BorderType::None, Local)
    }

    pub fn with_foreground(mut self, foreground: Color) -> Self {
        self.foreground = foreground;
        self
    }

    pub fn with_background(mut self, background: Color) -> Self {
        self.background = background;
        self
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme);
        self
    }

    pub fn with_layout<L: Layout<Id> + 'static>(mut self, mut layout: L) -> Self {
        let pending_children = layout.take_children();
        for child in &self.children {
            layout.add_child(child.widget.widget_id());
        }
        for child in &pending_children {
            layout.add_child(child.widget_id());
        }
        self.layout = Box::new(layout);
        for child in pending_children {
            self.children.push(PaneChild { widget: child });
        }
        self
    }

    pub fn with_show_focus(mut self, show_focus: bool) -> Self {
        self.show_focus = show_focus;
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

    /// Set the resize mode.  The ⅃ (U+2143) corner indicator is shown when the
    /// mode is anything other than [`ResizeMode::None`].
    pub fn with_resize(mut self, mode: ResizeMode) -> Self {
        self.resize_mode = mode;
        self
    }

    /// Convenience wrapper: `true` maps to [`ResizeMode::Both`], `false` to
    /// [`ResizeMode::None`].
    pub fn with_resizable(mut self, resizable: bool) -> Self {
        self.resize_mode = if resizable {
            ResizeMode::Both
        } else {
            ResizeMode::None
        };
        self
    }

    pub fn is_resizable(&self) -> bool {
        self.resize_mode != ResizeMode::None
    }

    pub fn resize_mode(&self) -> ResizeMode {
        self.resize_mode
    }

    pub fn add<W: WidgetNode<Id> + 'static>(mut self, child: W) -> Self {
        self.layout.add_child(child.widget_id());
        self.children.push(PaneChild {
            widget: Box::new(child),
        });
        self
    }

    pub fn add_boxed(mut self, child: Box<dyn WidgetNode<Id>>) -> Self {
        self.layout.add_child(child.widget_id());
        self.children.push(PaneChild { widget: child });
        self
    }

    pub fn on_action<F>(mut self, handler: F) -> Self
    where
        F: FnMut(&mut Pane<Id>, &crate::traits::UiAction) + 'static,
    {
        self.action_handlers.push(Box::new(handler));
        self
    }

    pub fn on_action_if<P, F>(mut self, predicate: P, mut handler: F) -> Self
    where
        P: Fn(&crate::traits::UiAction) -> bool + 'static,
        F: FnMut(&mut Pane<Id>, &crate::traits::UiAction) + 'static,
    {
        self.action_handlers.push(Box::new(move |pane, action| {
            if predicate(action) {
                handler(pane, action);
            }
        }));
        self
    }

    pub fn with_context_menu(mut self, mut menu: DropDownMenu<Id>) -> Self {
        menu = menu.with_open_mode(crate::components::drop_down_menu::MenuOpenMode::RightClick);
        self.context_menu = Some(menu);
        self
    }

    pub fn child_count(&self) -> usize {
        self.children.len()
    }

    pub fn child(&self, index: usize) -> Option<&dyn Widget> {
        self.children
            .get(index)
            .map(|child| child.widget.as_ref() as &dyn Widget)
    }

    pub fn child_mut(&mut self, index: usize) -> Option<&mut dyn Widget> {
        self.children
            .get_mut(index)
            .map(|child| child.widget.as_mut() as &mut dyn Widget)
    }

    pub fn child_as<T: 'static>(&self, index: usize) -> Option<&T> {
        self.child(index)?.as_any().downcast_ref::<T>()
    }

    pub fn child_as_mut<T: 'static>(&mut self, index: usize) -> Option<&mut T> {
        self.child_mut(index)?.as_any_mut().downcast_mut::<T>()
    }

    pub fn child_by_id(&self, id: &Id) -> Option<&dyn Widget> {
        self.children
            .iter()
            .find(|child| child.widget.widget_id() == id)
            .map(|child| child.widget.as_ref() as &dyn Widget)
            .or_else(|| self.border.child_by_id(id))
    }

    pub fn child_by_id_mut(&mut self, id: &Id) -> Option<&mut dyn Widget> {
        if let Some(child) = self
            .children
            .iter_mut()
            .find(|child| child.widget.widget_id() == id)
            .map(|child| child.widget.as_mut() as &mut dyn Widget)
        {
            return Some(child);
        }
        self.border.child_by_id_mut(id)
    }

    pub fn child_as_by_id<T: 'static>(&self, id: &Id) -> Option<&T> {
        self.child_by_id(id)?.as_any().downcast_ref::<T>()
    }

    pub fn child_as_by_id_mut<T: 'static>(&mut self, id: &Id) -> Option<&mut T> {
        self.child_by_id_mut(id)?.as_any_mut().downcast_mut::<T>()
    }

    pub fn get_value(&self, id: &Id) -> Option<ComponentValue> {
        let child = self.child_by_id(id)?;
        value_from_widget::<Id>(child)
    }

    pub fn set_value(&mut self, id: &Id, value: ComponentValue) -> bool
    where
        Id: Into<crate::system::Id>,
    {
        let Some(child) = self.child_by_id_mut(id) else {
            return false;
        };
        set_value_on_widget::<Id>(child, value)
    }

    pub fn replace_child<W: WidgetNode<Id> + 'static>(&mut self, index: usize, child: W) -> bool {
        let Some(slot) = self.children.get_mut(index) else {
            return false;
        };
        self.layout
            .replace_child(slot.widget.widget_id(), child.widget_id());
        slot.widget = Box::new(child);
        true
    }

    pub fn replace_child_boxed(&mut self, index: usize, child: Box<dyn WidgetNode<Id>>) -> bool {
        let Some(slot) = self.children.get_mut(index) else {
            return false;
        };
        self.layout
            .replace_child(slot.widget.widget_id(), child.widget_id());
        slot.widget = child;
        true
    }

    pub fn layout_mut(&mut self) -> &mut dyn Layout<Id> {
        self.layout.as_mut()
    }

    pub fn layout_as_mut<L: Layout<Id> + 'static>(&mut self) -> Option<&mut L> {
        self.layout.as_any_mut().downcast_mut::<L>()
    }

    pub fn layout_as_ref<L: Layout<Id> + 'static>(&self) -> Option<&L> {
        self.layout.as_any().downcast_ref::<L>()
    }

    pub fn active_child_index(&self) -> Option<usize> {
        match self.active_child {
            Some(FocusTarget::Body(index)) => Some(index),
            _ => None,
        }
    }

    pub fn active_child(&self) -> Option<&dyn Widget> {
        match self.active_child {
            Some(FocusTarget::Top(index)) => self.border.top_child(index),
            Some(FocusTarget::Body(index)) => self.child(index),
            Some(FocusTarget::Bottom(index)) => self.border.bottom_child(index),
            None => None,
        }
    }

    pub fn active_child_as<T: 'static>(&self) -> Option<&T> {
        self.active_child()?.as_any().downcast_ref::<T>()
    }

    pub fn active_child_as_mut<T: 'static>(&mut self) -> Option<&mut T> {
        match self.active_child {
            Some(FocusTarget::Top(index)) => self
                .border
                .top_child_mut(index)
                .and_then(|child| child.as_any_mut().downcast_mut::<T>()),
            Some(FocusTarget::Body(index)) => self.child_as_mut(index),
            Some(FocusTarget::Bottom(index)) => self
                .border
                .bottom_child_mut(index)
                .and_then(|child| child.as_any_mut().downcast_mut::<T>()),
            None => None,
        }
    }

    pub fn set_active_child(&mut self, index: Option<usize>) {
        self.active_child = index
            .filter(|&idx| {
                self.children
                    .get(idx)
                    .is_some_and(|child| child.widget.can_focus())
            })
            .map(FocusTarget::Body);
        self.sync_child_focus();
    }

    pub fn child_areas(&self, area: Rect) -> Vec<Rect> {
        let Some(content_area) = self.content_area(area) else {
            return Vec::new();
        };

        let child_areas = self
            .layout
            .child_areas(content_area, &child_items(&self.children));
        self.children
            .iter()
            .filter_map(|child| {
                child_areas
                    .iter()
                    .find(|(id, _)| id == child.widget.widget_id())
                    .map(|(_, area)| *area)
            })
            .collect()
    }

    pub fn tooltip_at(&self, area: Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        let child_areas = self.child_areas(area);
        for (index, child_area) in child_areas.iter().copied().enumerate().rev() {
            if !point_in_rect(column, row, child_area) {
                continue;
            }
            let child = &self.children[index].widget;
            if let Some(pane) = child.as_any().downcast_ref::<Pane<Id>>() {
                if let Some(target) = pane.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(split) = child.as_any().downcast_ref::<SplitPane<Id>>() {
                if let Some(target) = split.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(button) = child.as_any().downcast_ref::<Button<Id>>() {
                if let Some(target) = button.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(label) = child.as_any().downcast_ref::<Label<Id>>() {
                if let Some(target) = label.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(checkbox) = child.as_any().downcast_ref::<CheckBox<Id>>() {
                if let Some(target) = checkbox.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(input) = child.as_any().downcast_ref::<Input<Id>>() {
                if let Some(target) = input.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(select) = child.as_any().downcast_ref::<SelectBox<Id>>() {
                if let Some(target) = select.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(select) = child.as_any().downcast_ref::<SelectMultiple<Id>>() {
                if let Some(target) = select.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(list) = child.as_any().downcast_ref::<ListView<Id>>() {
                if let Some(target) = list.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(tree) = child.as_any().downcast_ref::<TreeView<Id>>() {
                if let Some(target) = tree.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(table) = child.as_any().downcast_ref::<TableView<Id>>() {
                if let Some(target) = table.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if let Some(toggle) = child.as_any().downcast_ref::<ToggleSwitch<Id>>() {
                if let Some(target) = toggle.tooltip_at(child_area, column, row) {
                    return Some(target);
                }
            } else if child.as_any().downcast_ref::<RadioGroup<Id>>().is_some() {
                continue;
            }
        }
        None
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for Pane<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for Pane<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        self.sync_child_focus();
    }

    fn can_focus(&self) -> bool {
        (0..self.border.top_len()).any(|index| {
            self.border
                .top_child(index)
                .is_some_and(|child| child.can_focus())
        }) || self.children.iter().any(|child| child.widget.can_focus())
            || (0..self.border.bottom_len()).any(|index| {
                self.border
                    .bottom_child(index)
                    .is_some_and(|child| child.can_focus())
            })
    }

    fn focus_first(&mut self) {
        self.focused = true;
        self.active_child = self.first_focusable_child_index();
        self.sync_child_focus();
        if let Some(target) = self.active_child {
            self.focus_target_mut(target).focus_first();
        }
    }

    fn focus_last(&mut self) {
        self.focused = true;
        self.active_child = self.last_focusable_child_index();
        self.sync_child_focus();
        if let Some(target) = self.active_child {
            self.focus_target_mut(target).focus_last();
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for Pane<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if self.theme_binding.has_override() {
            return;
        }
        let child_theme = self
            .inherited_border_type
            .map(|border_type| {
                let mut derived = theme.clone();
                let border_text = match border_type {
                    BorderType::None => "none".to_string(),
                    BorderType::Inset => "inset".to_string(),
                    BorderType::Square => "square".to_string(),
                    BorderType::Plain => "plain".to_string(),
                    BorderType::Rounded => "rounded".to_string(),
                    BorderType::Double => "double".to_string(),
                };
                derived.set(
                    crate::themes::THEME_PANE_BORDER_TYPE,
                    crate::themes::ThemeValue::Text(border_text.clone()),
                );
                derived.set(
                    crate::themes::THEME_BORDER_TYPE,
                    crate::themes::ThemeValue::Text(border_text),
                );
                derived
            })
            .unwrap_or_else(|| theme.clone());
        for child in &mut self.children {
            child.widget.apply_theme(child_theme.clone());
        }
        for index in 0..self.border.top_len() {
            if let Some(child) = self.border.top_child_mut(index) {
                child.apply_theme(child_theme.clone());
            }
        }
        for index in 0..self.border.bottom_len() {
            if let Some(child) = self.border.bottom_child_mut(index) {
                child.apply_theme(child_theme.clone());
            }
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static> HandleEvent for Pane<Id> {
    fn handles_pointer(&self, area: Rect, column: u16, row: u16) -> bool {
        if point_in_rect(column, row, area) {
            return true;
        }

        if let Some(top_area) = self.top_border_area(area) {
            for (index, child_area) in self.top_border_child_areas(top_area) {
                if self
                    .border
                    .top_child(index)
                    .is_some_and(|child| child.handles_pointer(child_area, column, row))
                {
                    return true;
                }
            }
        }

        if let Some(bottom_area) = self.bottom_border_area(area) {
            for (index, child_area) in self.bottom_border_child_areas(bottom_area) {
                if self
                    .border
                    .bottom_child(index)
                    .is_some_and(|child| child.handles_pointer(child_area, column, row))
                {
                    return true;
                }
            }
        }

        for (index, child_area) in self.child_areas(area).into_iter().enumerate() {
            if self.children[index]
                .widget
                .handles_pointer(child_area, column, row)
            {
                return true;
            }
        }

        false
    }

    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        if let Some(menu) = self.context_menu.as_mut() {
            let result = menu.handle_event(area, event, bus);
            if result.is_consumed() {
                return result;
            }
        }
        let layout_children = child_items(&self.children);
        match event {
            UiRawEvent::Activate | UiRawEvent::MoveUp | UiRawEvent::MoveDown => {
                self.dispatch_to_active_child(area, event, bus)
            }
            UiRawEvent::ScrollUp { column, row }
            | UiRawEvent::ScrollDown { column, row }
            | UiRawEvent::ScrollLeft { column, row }
            | UiRawEvent::ScrollRight { column, row } => {
                self.dispatch_to_hovered_child(area, column, row, event, bus)
            }
            UiRawEvent::MouseDrag { column, row } => {
                if self.handle_resize_drag(area, column, row) {
                    return EventResult::Handled;
                }
                if self.layout.mouse_drag(area, &layout_children, column, row) {
                    EventResult::Handled
                } else {
                    if let Some((target, active_area)) = self.active_target_area(area) {
                        let child_result =
                            self.focus_target_mut(target)
                                .handle_event(active_area, event, bus);
                        if child_result != EventResult::Bubble {
                            return child_result;
                        }
                    }
                    self.dispatch_to_hovered_child(area, column, row, event, bus)
                }
            }
            UiRawEvent::MouseUp { column, row } => {
                if self.handle_resize_release(column, row) {
                    return EventResult::Handled;
                }
                if self.layout.mouse_up(area, &layout_children, column, row) {
                    EventResult::Handled
                } else {
                    if let Some((target, active_area)) = self.active_target_area(area) {
                        let child_result =
                            self.focus_target_mut(target)
                                .handle_event(active_area, event, bus);
                        if child_result != EventResult::Bubble {
                            return child_result;
                        }
                    }
                    self.dispatch_to_hovered_child(area, column, row, event, bus)
                }
            }
            UiRawEvent::KeyPress(key) => {
                let child_result = self.dispatch_to_active_child(area, event, bus);
                if child_result != EventResult::Bubble {
                    return child_result;
                }

                if !self.focused {
                    return EventResult::Bubble;
                }

                let hotkey_result = self.handle_hotkey(key, bus);
                if hotkey_result != EventResult::Bubble {
                    return hotkey_result;
                }

                match key.code {
                    KeyCode::Tab if key.modifiers.contains(KeyModifiers::SHIFT) => {
                        self.focus_prev_child()
                    }
                    KeyCode::BackTab => self.focus_prev_child(),
                    KeyCode::Tab => self.focus_next_child(),
                    _ => EventResult::Bubble,
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                if self.handle_resize_press(area, column, row) {
                    return EventResult::Handled;
                }
                if self.layout.mouse_down(area, &layout_children, column, row) {
                    return EventResult::Handled;
                }
                let child_areas = self.child_areas(area);
                if let Some((target, active_area)) = self.active_target_area(area)
                    && !point_in_rect(column, row, active_area)
                {
                    let child_result =
                        self.focus_target_mut(target)
                            .handle_event(active_area, event, bus);
                    if child_result != EventResult::Bubble {
                        return child_result;
                    }
                }

                if let Some(top_area) = self.top_border_area(area) {
                    for (index, child_area) in
                        self.top_border_child_areas(top_area).into_iter().rev()
                    {
                        let Some(child) = self.border.top_child(index) else {
                            continue;
                        };
                        if !child.handles_pointer(child_area, column, row) {
                            continue;
                        }
                        if self
                            .border
                            .top_child(index)
                            .is_some_and(|child| child.can_focus())
                        {
                            self.active_child = Some(FocusTarget::Top(index));
                        }
                        self.sync_child_focus();
                        let Some(child) = self.border.top_child_mut(index) else {
                            return EventResult::Handled;
                        };
                        let child_result = child.handle_event(child_area, event, bus);
                        if child_result != EventResult::Bubble {
                            return child_result;
                        }
                        return EventResult::Handled;
                    }
                }

                for (index, child_area) in child_areas.iter().copied().enumerate().rev() {
                    if !self.children[index]
                        .widget
                        .handles_pointer(child_area, column, row)
                    {
                        continue;
                    }
                    if self.children[index].widget.can_focus() {
                        self.active_child = Some(FocusTarget::Body(index));
                    }
                    self.sync_child_focus();
                    let child_result = self.children[index]
                        .widget
                        .handle_event(child_area, event, bus);
                    if child_result != EventResult::Bubble {
                        return child_result;
                    }
                    return EventResult::Handled;
                }

                if let Some(bottom_area) = self.bottom_border_area(area) {
                    for (index, child_area) in self
                        .bottom_border_child_areas(bottom_area)
                        .into_iter()
                        .rev()
                    {
                        let Some(child) = self.border.bottom_child(index) else {
                            continue;
                        };
                        if !child.handles_pointer(child_area, column, row) {
                            continue;
                        }
                        if self
                            .border
                            .bottom_child(index)
                            .is_some_and(|child| child.can_focus())
                        {
                            self.active_child = Some(FocusTarget::Bottom(index));
                        }
                        self.sync_child_focus();
                        let Some(child) = self.border.bottom_child_mut(index) else {
                            return EventResult::Handled;
                        };
                        let child_result = child.handle_event(child_area, event, bus);
                        if child_result != EventResult::Bubble {
                            return child_result;
                        }
                        return EventResult::Handled;
                    }
                }
                EventResult::Bubble
            }
            UiRawEvent::MouseMove { column, row } => {
                let mut dirty = self.update_resize_hover(area, column, row);
                dirty |= self.layout.mouse_move(area, &layout_children, column, row);
                let child_areas = self.child_areas(area);
                let mut consumed = false;
                for (index, child_area) in child_areas.iter().copied().enumerate() {
                    let result = self.children[index]
                        .widget
                        .handle_event(child_area, event, bus);
                    consumed |= result.is_consumed();
                    dirty |= result.is_dirty();
                }
                let in_area = child_areas
                    .iter()
                    .any(|child_area| point_in_rect(column, row, *child_area));
                match (consumed || in_area, dirty) {
                    (true, true) => EventResult::Handled,
                    (true, false) => EventResult::HandledClean,
                    (false, true) => EventResult::Dirty,
                    (false, false) => EventResult::Bubble,
                }
            }
            UiRawEvent::MouseDownRight { column, row } => {
                self.dispatch_to_hovered_child(area, column, row, event, bus)
            }
        }
    }

    fn handle_hotkey(
        &mut self,
        key: crossterm::event::KeyEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        for index in 0..self.children.len() {
            let result = self.children[index].widget.handle_hotkey(key, bus);
            if result == EventResult::Bubble {
                continue;
            }
            if self.children[index].widget.can_focus() {
                self.active_child = Some(FocusTarget::Body(index));
                self.sync_child_focus();
            }
            return result;
        }
        EventResult::Bubble
    }

    fn handle_action(&mut self, action: &crate::traits::UiAction) {
        let mut handlers = std::mem::take(&mut self.action_handlers);
        for handler in &mut handlers {
            handler(self, action);
        }
        self.action_handlers = handlers;

        if let Some(menu) = self.context_menu.as_mut() {
            menu.handle_action(action);
        }

        for child in &mut self.children {
            child.widget.handle_action(action);
        }
    }

    fn drain_actions(&mut self) -> Vec<crate::traits::UiAction> {
        let mut actions = Vec::new();
        for index in 0..self.border.top_len() {
            if let Some(child) = self.border.top_child_mut(index) {
                actions.extend(child.drain_actions());
            }
        }
        for index in 0..self.border.bottom_len() {
            if let Some(child) = self.border.bottom_child_mut(index) {
                actions.extend(child.drain_actions());
            }
        }
        if let Some(menu) = self.context_menu.as_mut() {
            actions.extend(menu.drain_actions());
        }
        for child in &mut self.children {
            actions.extend(child.widget.drain_actions());
        }
        actions
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for Pane<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let resolved_theme = self.theme_binding.resolve(&ctx.theme);
        let child_theme = self
            .inherited_border_type
            .map(|border_type| {
                let mut theme = resolved_theme.clone();
                let border_text = match border_type {
                    BorderType::None => "none".to_string(),
                    BorderType::Inset => "inset".to_string(),
                    BorderType::Square => "square".to_string(),
                    BorderType::Plain => "plain".to_string(),
                    BorderType::Rounded => "rounded".to_string(),
                    BorderType::Double => "double".to_string(),
                };
                theme.set(
                    crate::themes::THEME_PANE_BORDER_TYPE,
                    crate::themes::ThemeValue::Text(border_text.clone()),
                );
                theme.set(
                    crate::themes::THEME_BORDER_TYPE,
                    crate::themes::ThemeValue::Text(border_text),
                );
                theme
            })
            .unwrap_or_else(|| resolved_theme.clone());
        let child_ctx = ctx.clone().with_theme(child_theme);

        let normal = resolved_theme.fgbg_or_default(THEME_NORMAL);
        let block_style = Style::default().fg(normal.fg).bg(normal.bg);
        frame.render_widget(Block::default().style(block_style), area);

        let border = if self.focused && self.show_focus {
            self.effective_border_with_theme(&resolved_theme)
                .with_style(
                    Style::default().fg(resolved_theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
                )
        } else {
            self.effective_border_with_theme(&resolved_theme)
                .with_style(Style::default().fg(resolved_theme.fgbg_or_default(THEME_BORDER).fg))
        };

        let Some(_content_area) = border.render(frame, area) else {
            return;
        };

        let top_component_area = self.border.top_area(area, &border);
        let bottom_component_area = self.border.bottom_area(area, &border);

        let Some(content_area) = self.border.content_area(area, &border) else {
            return;
        };

        if content_area.width == 0 || content_area.height == 0 {
            return;
        }

        let child_areas = self
            .layout
            .child_areas(content_area, &child_items(&self.children));
        let mut deferred_active: Option<(&Id, Rect)> = None;

        for (child_id, child_area) in &child_areas {
            let is_active = self.active_child
                == self
                    .children
                    .iter()
                    .position(|child| child.widget.widget_id() == child_id)
                    .map(FocusTarget::Body);

            if is_active {
                deferred_active = Some((child_id, *child_area));
                continue;
            }

            if let Some(child) = self
                .children
                .iter()
                .find(|child| child.widget.widget_id() == child_id)
            {
                child
                    .widget
                    .render_with_context(frame, *child_area, &child_ctx);
            }
        }

        if let Some((active_id, active_area)) = deferred_active
            && let Some(child) = self
                .children
                .iter()
                .find(|child| child.widget.widget_id() == active_id)
        {
            child
                .widget
                .render_with_context(frame, active_area, &child_ctx);
        }

        if let Some(title_area) = top_component_area {
            self.render_top_border(
                frame,
                title_area,
                &child_ctx,
                &border,
                &resolved_theme,
                normal.bg,
            );
        }

        if let Some(bottom_area) = bottom_component_area {
            self.render_bottom_border(frame, bottom_area, &child_ctx, &border, &resolved_theme);
        }

        self.render_resize_handle(frame.buffer_mut(), area, &resolved_theme);
        self.layout.render_overlay(
            content_area,
            &child_items(&self.children),
            &self
                .children
                .iter()
                .map(|child| child.widget.as_ref())
                .collect::<Vec<_>>(),
            frame.buffer_mut(),
            &resolved_theme,
        );
        if let Some(menu) = self.context_menu.as_ref() {
            menu.render_with_context(frame, area, &child_ctx);
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for Pane<Id> {
    fn size_hint(&self) -> SizeHint {
        let content = self.layout.content_size_hint(&child_items(&self.children));
        let border = self.effective_border();
        let top_size = self.top_border_preferred_size();
        let bottom_size = self.bottom_border_preferred_size();
        let top_extra = if border.has_border() {
            top_size.height.saturating_sub(1)
        } else {
            top_size.height
        };
        let bottom_extra = if border.has_border() {
            bottom_size.height.saturating_sub(1)
        } else {
            bottom_size.height
        };
        let band_w = top_size.width.max(bottom_size.width);

        let add_overhead = |size: ComponentSize| {
            ComponentSize::new(
                size.width
                    .max(band_w)
                    .saturating_add(border.width_overhead()),
                size.height
                    .saturating_add(top_extra)
                    .saturating_add(bottom_extra)
                    .saturating_add(border.height_overhead()),
            )
        };

        let preferred = self.size_constraint.apply_to({
            let s = add_overhead(content.preferred);
            ComponentSize::new(s.width.max(1), s.height.max(1))
        });
        let min = self.size_constraint.apply_to({
            let s = add_overhead(content.min);
            ComponentSize::new(s.width.max(1), s.height.max(1))
        });
        let max = content.max.map(|m| add_overhead(m));

        SizeHint::new(min, preferred, max)
    }
}

impl<Id: Clone + Eq + Hash + 'static> Pane<Id> {
    fn effective_border(&self) -> BorderStyle {
        let theme = self.theme_binding.resolve(&Theme::default());
        self.effective_border_with_theme(&theme)
    }

    fn effective_border_with_theme(&self, theme: &Theme) -> BorderStyle {
        self.border.visual().clone().with_theme_keys(
            theme,
            &[THEME_PANE_BORDER_TYPE, crate::themes::THEME_BORDER_TYPE],
        )
    }

    fn top_border_area(&self, area: Rect) -> Option<Rect> {
        let border = self.effective_border();
        self.border.top_area(area, &border)
    }

    fn bottom_border_area(&self, area: Rect) -> Option<Rect> {
        let border = self.effective_border();
        self.border.bottom_area(area, &border)
    }

    fn dispatch_to_active_child(
        &mut self,
        area: Rect,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        let Some((target, child_area)) = self.active_target_area(area) else {
            return EventResult::Bubble;
        };
        self.focus_target_mut(target)
            .handle_event(child_area, event, bus)
    }

    fn dispatch_to_hovered_child(
        &mut self,
        area: Rect,
        column: u16,
        row: u16,
        event: UiRawEvent,
        bus: &mut EventBus,
    ) -> EventResult {
        if let Some(title_area) = self.top_border_area(area) {
            for (index, child_area) in self.top_border_child_areas(title_area).into_iter().rev() {
                if self
                    .border
                    .top_child(index)
                    .is_some_and(|child| child.handles_pointer(child_area, column, row))
                {
                    let Some(child) = self.border.top_child_mut(index) else {
                        return EventResult::Bubble;
                    };
                    return child.handle_event(child_area, event, bus);
                }
            }
        }
        if let Some(bottom_area) = self.bottom_border_area(area) {
            for (index, child_area) in self
                .bottom_border_child_areas(bottom_area)
                .into_iter()
                .rev()
            {
                if self
                    .border
                    .bottom_child(index)
                    .is_some_and(|child| child.handles_pointer(child_area, column, row))
                {
                    let Some(child) = self.border.bottom_child_mut(index) else {
                        return EventResult::Bubble;
                    };
                    return child.handle_event(child_area, event, bus);
                }
            }
        }
        let child_areas = self.child_areas(area);
        for (index, child_area) in child_areas.iter().copied().enumerate().rev() {
            if !self.children[index]
                .widget
                .handles_pointer(child_area, column, row)
            {
                continue;
            }
            return self.children[index]
                .widget
                .handle_event(child_area, event, bus);
        }
        EventResult::Bubble
    }

    fn focus_next_child(&mut self) -> EventResult {
        if !self.can_focus() {
            return EventResult::Bubble;
        }

        match self.active_child {
            Some(index) => {
                let Some(next_index) = self.next_focusable_child_index(index) else {
                    return EventResult::Bubble;
                };
                self.active_child = Some(next_index);
                self.sync_child_focus();
                self.focus_target_mut(next_index).focus_first();
                EventResult::Handled
            }
            None => {
                let Some(first_index) = self.first_focusable_child_index() else {
                    return EventResult::Bubble;
                };
                self.active_child = Some(first_index);
                self.sync_child_focus();
                self.focus_target_mut(first_index).focus_first();
                EventResult::Handled
            }
        }
    }

    fn focus_prev_child(&mut self) -> EventResult {
        if !self.can_focus() {
            return EventResult::Bubble;
        }

        match self.active_child {
            Some(index) => {
                let Some(prev_index) = self.prev_focusable_child_index(index) else {
                    return EventResult::Bubble;
                };
                self.active_child = Some(prev_index);
                self.sync_child_focus();
                self.focus_target_mut(prev_index).focus_last();
                EventResult::Handled
            }
            None => {
                let Some(last_index) = self.last_focusable_child_index() else {
                    return EventResult::Bubble;
                };
                self.active_child = Some(last_index);
                self.sync_child_focus();
                self.focus_target_mut(last_index).focus_last();
                EventResult::Handled
            }
        }
    }

    fn sync_child_focus(&mut self) {
        if self.focused {
            self.active_child = self
                .active_child
                .filter(|&target| self.focus_target(target).can_focus())
                .or_else(|| self.first_focusable_child_index());
        } else if self
            .active_child
            .is_some_and(|target| !self.focus_target(target).can_focus())
        {
            self.active_child = None;
        }

        for index in 0..self.border.top_len() {
            if let Some(child) = self.border.top_child_mut(index) {
                child.set_focused(
                    self.focused && self.active_child == Some(FocusTarget::Top(index)),
                );
            }
        }
        for (index, child) in self.children.iter_mut().enumerate() {
            child
                .widget
                .set_focused(self.focused && self.active_child == Some(FocusTarget::Body(index)));
        }
        for index in 0..self.border.bottom_len() {
            if let Some(child) = self.border.bottom_child_mut(index) {
                child.set_focused(
                    self.focused && self.active_child == Some(FocusTarget::Bottom(index)),
                );
            }
        }
    }

    fn first_focusable_child_index(&self) -> Option<FocusTarget> {
        self.ordered_focus_targets().into_iter().next()
    }

    fn last_focusable_child_index(&self) -> Option<FocusTarget> {
        self.ordered_focus_targets().into_iter().last()
    }

    fn next_focusable_child_index(&self, current: FocusTarget) -> Option<FocusTarget> {
        let targets = self.ordered_focus_targets();
        let current_index = targets.iter().position(|target| *target == current)?;
        targets
            .into_iter()
            .skip(current_index.saturating_add(1))
            .next()
    }

    fn prev_focusable_child_index(&self, current: FocusTarget) -> Option<FocusTarget> {
        let targets = self.ordered_focus_targets();
        let current_index = targets.iter().position(|target| *target == current)?;
        targets.into_iter().take(current_index).last()
    }

    fn content_area(&self, area: Rect) -> Option<Rect> {
        let border = self.effective_border();
        self.border.content_area(area, &border)
    }

    fn is_resize_handle_hit(&self, area: Rect, column: u16, row: u16) -> bool {
        if self.resize_mode == ResizeMode::None
            || self.resize_drag_origin.is_some() && (area.width == 0 || area.height == 0)
        {
            return false;
        }
        let border = self.effective_border();
        if !border.has_border() || area.width < 2 || area.height < 2 {
            return false;
        }
        let handle_x = area.x.saturating_add(area.width.saturating_sub(1));
        let handle_y = area.y.saturating_add(area.height.saturating_sub(1));
        column == handle_x && row == handle_y
    }

    fn update_resize_hover(&mut self, area: Rect, column: u16, row: u16) -> bool {
        let prev = self.resize_hovered;
        self.resize_hovered =
            self.resize_drag_origin.is_some() || self.is_resize_handle_hit(area, column, row);
        self.resize_hovered != prev
    }

    fn handle_resize_press(&mut self, area: Rect, column: u16, row: u16) -> bool {
        if !self.is_resize_handle_hit(area, column, row) {
            return false;
        }
        self.resize_hovered = true;
        self.resize_drag_origin = Some(PaneResizeDrag {
            column,
            row,
            width: area.width.max(1),
            height: area.height.max(1),
        });
        true
    }

    fn handle_resize_drag(&mut self, area: Rect, column: u16, row: u16) -> bool {
        let Some(origin) = self.resize_drag_origin else {
            return false;
        };
        if matches!(self.resize_mode, ResizeMode::Horizontal | ResizeMode::Both) {
            let width = adjusted_dimension(
                origin.width,
                column as i32 - origin.column as i32,
                self.minimum_resize_width(area),
            );
            self.size_constraint.width = Some(width);
        }
        if matches!(self.resize_mode, ResizeMode::Vertical | ResizeMode::Both) {
            let height = adjusted_dimension(
                origin.height,
                row as i32 - origin.row as i32,
                self.minimum_resize_height(area),
            );
            self.size_constraint.height = Some(height);
        }
        self.resize_hovered = true;
        true
    }

    fn handle_resize_release(&mut self, column: u16, row: u16) -> bool {
        if self.resize_drag_origin.is_none() {
            return false;
        }
        self.resize_drag_origin = None;
        self.resize_hovered = false;
        let _ = (column, row);
        true
    }

    fn minimum_resize_width(&self, area: Rect) -> u16 {
        let border = self.effective_border();
        let border_width = if border.has_border() { 2 } else { 0 };
        let content_min = self
            .content_area(area)
            .map(|_| {
                self.layout
                    .preferred_size(&child_items(&self.children))
                    .width
                    .min(6)
            })
            .unwrap_or(1)
            .max(1);
        content_min.saturating_add(border_width)
    }

    fn minimum_resize_height(&self, _area: Rect) -> u16 {
        let border = self.effective_border();
        let border_height = if border.has_border() { 2 } else { 0 };
        let title_height = self.top_border_height(border.has_border());
        let bottom_height = self.bottom_border_height(border.has_border());
        self.layout
            .preferred_size(&child_items(&self.children))
            .height
            .min(4)
            .saturating_add(border_height)
            .saturating_add(title_height)
            .saturating_add(bottom_height)
            .max(1)
    }

    fn top_border_preferred_size(&self) -> ComponentSize {
        self.border.top_preferred_size()
    }

    fn bottom_border_preferred_size(&self) -> ComponentSize {
        self.border.bottom_preferred_size()
    }

    fn top_border_height(&self, _bordered: bool) -> u16 {
        self.top_border_preferred_size().height
    }

    fn bottom_border_height(&self, _bordered: bool) -> u16 {
        self.bottom_border_preferred_size().height
    }

    fn top_border_child_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        self.border.top_child_areas(area)
    }

    fn bottom_border_child_areas(&self, area: Rect) -> Vec<(usize, Rect)> {
        self.border.bottom_child_areas(area)
    }

    fn render_top_border(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        ctx: &ComponentContext,
        border_style: &BorderStyle,
        theme: &Theme,
        background: Color,
    ) {
        self.border.render_top_band(
            frame,
            area,
            ctx,
            border_style,
            theme,
            self.focused,
            background,
        );
    }

    fn render_bottom_border(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        ctx: &ComponentContext,
        border_style: &BorderStyle,
        theme: &Theme,
    ) {
        self.border
            .render_bottom_band(frame, area, ctx, border_style, theme, self.focused);
    }

    fn render_resize_handle(&self, buf: &mut ratatui::buffer::Buffer, area: Rect, theme: &Theme) {
        if self.resize_mode == ResizeMode::None {
            return;
        }
        // When a parent SplitPane manages this pane's size, suppress the
        // corner indicator — resizing is done via the split bar instead.
        if theme.bool_from_keys_or_default(&[THEME_SPLIT_MANAGED], false) {
            return;
        }
        let border = self.effective_border();
        if !border.has_border() || area.width < 2 || area.height < 2 {
            return;
        }
        let handle_x = area.x.saturating_add(area.width.saturating_sub(1));
        let handle_y = area.y.saturating_add(area.height.saturating_sub(1));
        // ⅃ (U+2143) — dim in border color, bright (THEME_BORDER_RESIZE) when hovered.
        let colors = if self.resize_hovered {
            theme.fgbg_or_default(THEME_BORDER_RESIZE)
        } else {
            theme.fgbg_or_default(THEME_BORDER)
        };
        if let Some(cell) = buf.cell_mut((handle_x, handle_y)) {
            cell.set_symbol("\u{2143}"); // ⅃
            cell.set_fg(colors.fg);
            cell.set_bg(colors.bg);
        }
    }

    fn ordered_focus_targets(&self) -> Vec<FocusTarget> {
        let mut targets = Vec::new();
        for index in 0..self.border.top_len() {
            if self
                .border
                .top_child(index)
                .is_some_and(|child| child.can_focus())
            {
                targets.push(FocusTarget::Top(index));
            }
        }
        for (index, child) in self.children.iter().enumerate() {
            if child.widget.can_focus() {
                targets.push(FocusTarget::Body(index));
            }
        }
        for index in 0..self.border.bottom_len() {
            if self
                .border
                .bottom_child(index)
                .is_some_and(|child| child.can_focus())
            {
                targets.push(FocusTarget::Bottom(index));
            }
        }
        targets
    }

    fn focus_target(&self, target: FocusTarget) -> &dyn Widget {
        match target {
            FocusTarget::Top(index) => self.border.top_child(index).expect("top border child"),
            FocusTarget::Body(index) => self.children[index].widget.as_ref(),
            FocusTarget::Bottom(index) => self
                .border
                .bottom_child(index)
                .expect("bottom border child"),
        }
    }

    fn focus_target_mut(&mut self, target: FocusTarget) -> &mut dyn Widget {
        match target {
            FocusTarget::Top(index) => self.border.top_child_mut(index).expect("top border child"),
            FocusTarget::Body(index) => self.children[index].widget.as_mut(),
            FocusTarget::Bottom(index) => self
                .border
                .bottom_child_mut(index)
                .expect("bottom border child"),
        }
    }

    fn active_target_area(&self, area: Rect) -> Option<(FocusTarget, Rect)> {
        match self.active_child? {
            FocusTarget::Top(index) => {
                let top_area = self.top_border_area(area)?;
                self.top_border_child_areas(top_area)
                    .into_iter()
                    .find(|(child_index, _)| *child_index == index)
                    .map(|(_, rect)| (FocusTarget::Top(index), rect))
            }
            FocusTarget::Body(index) => self
                .child_areas(area)
                .get(index)
                .copied()
                .map(|rect| (FocusTarget::Body(index), rect)),
            FocusTarget::Bottom(index) => {
                let bottom_area = self.bottom_border_area(area)?;
                self.bottom_border_child_areas(bottom_area)
                    .into_iter()
                    .find(|(child_index, _)| *child_index == index)
                    .map(|(_, rect)| (FocusTarget::Bottom(index), rect))
            }
        }
    }
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

fn adjusted_dimension(base: u16, delta: i32, minimum: u16) -> u16 {
    let adjusted = (base as i32 + delta).max(minimum as i32);
    adjusted.min(u16::MAX as i32) as u16
}

fn value_from_widget<Id>(widget: &dyn Widget) -> Option<ComponentValue>
where
    Id: Clone + Eq + Hash + 'static,
{
    if let Some(label) = widget.as_any().downcast_ref::<Label<Id>>() {
        return Some(label.value());
    }
    if let Some(input) = widget.as_any().downcast_ref::<Input<Id>>() {
        return Some(input.value());
    }
    if let Some(checkbox) = widget.as_any().downcast_ref::<CheckBox<Id>>() {
        return Some(checkbox.value());
    }
    if let Some(select) = widget.as_any().downcast_ref::<SelectBox<Id>>() {
        return Some(select.value());
    }
    if let Some(progress) = widget.as_any().downcast_ref::<ProgressBar<Id>>() {
        return Some(progress.value());
    }
    if let Some(list) = widget.as_any().downcast_ref::<ListView<Id>>() {
        return Some(list.value());
    }
    if let Some(tree) = widget.as_any().downcast_ref::<TreeView<Id>>() {
        return Some(tree.value());
    }
    if let Some(toggle) = widget.as_any().downcast_ref::<ToggleSwitch<Id>>() {
        return Some(toggle.value());
    }
    if let Some(radio) = widget.as_any().downcast_ref::<RadioGroup<Id>>() {
        return Some(radio.value());
    }
    None
}

fn set_value_on_widget<Id>(widget: &mut dyn Widget, value: ComponentValue) -> bool
where
    Id: Clone + Eq + Hash + Into<crate::system::Id> + 'static,
{
    if let Some(label) = widget.as_any_mut().downcast_mut::<Label<Id>>() {
        return label.set_value(value);
    }
    if let Some(input) = widget.as_any_mut().downcast_mut::<Input<Id>>() {
        return input.set_value(value);
    }
    if let Some(checkbox) = widget.as_any_mut().downcast_mut::<CheckBox<Id>>() {
        return checkbox.set_value(value);
    }
    if let Some(select) = widget.as_any_mut().downcast_mut::<SelectBox<Id>>() {
        return select.set_value(value);
    }
    if let Some(progress) = widget.as_any_mut().downcast_mut::<ProgressBar<Id>>() {
        return progress.set_value(value);
    }
    if let Some(list) = widget.as_any_mut().downcast_mut::<ListView<Id>>() {
        return list.set_value(value);
    }
    if let Some(tree) = widget.as_any_mut().downcast_mut::<TreeView<Id>>() {
        return tree.set_value(value);
    }
    if let Some(toggle) = widget.as_any_mut().downcast_mut::<ToggleSwitch<Id>>() {
        return toggle.set_value(value);
    }
    if let Some(radio) = widget.as_any_mut().downcast_mut::<RadioGroup<Id>>() {
        return radio.set_value(value);
    }
    false
}

fn child_items<Id: Clone + Eq + Hash + 'static>(children: &[PaneChild<Id>]) -> Vec<LayoutItem<Id>> {
    children
        .iter()
        .map(|child| LayoutItem {
            id: child.widget.widget_id().clone(),
            size_hint: child.widget.size_hint(),
        })
        .collect()
}
