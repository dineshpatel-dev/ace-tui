use std::hash::Hash;
use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::components::border::{
    BorderPropagation, BorderStyle, BorderType, ComponentBorder, ControlChrome,
};
use crate::components::padding::{Padding, inset_rect};
use crate::components::popup_list::{
    PopupListRenderInfo, PopupListStyle, draw_popup_list, measure_popup_list, point_inside_popup,
    popup_index_from_point,
};
use crate::system::{EventBus, Id as CoreId};
use crate::text::{clip_to_width, screen_width};
use crate::themes::{THEME_NORMAL, THEME_PRIMARY, Theme, ThemeScope};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, GetValue, HandleEvent,
    Identified, Render, SetValue, SizeConstraint, SizeHint, ThemeBinding, Themed, UiAction,
    UiActionPayload, UiComponentEvent, UiComponentType, UiRawEvent,
};

#[derive(Clone, Debug)]
pub struct DropDownMenuItem {
    pub key: String,
    pub value: String,
    pub disabled: bool,
    pub separator: bool,
    pub accelerator: Option<char>,
    pub checked: Option<bool>,
    pub radio_group: Option<String>,
    pub radio_selected: bool,
    pub children: Vec<DropDownMenuItem>,
}

impl DropDownMenuItem {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            disabled: false,
            separator: false,
            accelerator: None,
            checked: None,
            radio_group: None,
            radio_selected: false,
            children: Vec::new(),
        }
    }

    pub fn separator() -> Self {
        Self {
            key: String::new(),
            value: String::new(),
            disabled: true,
            separator: true,
            accelerator: None,
            checked: None,
            radio_group: None,
            radio_selected: false,
            children: Vec::new(),
        }
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_children(mut self, children: Vec<DropDownMenuItem>) -> Self {
        self.children = children;
        self
    }

    pub fn with_accelerator(mut self, accelerator: char) -> Self {
        self.accelerator = Some(accelerator);
        self
    }

    pub fn with_checkbox(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn with_radio(mut self, group: impl Into<String>, selected: bool) -> Self {
        self.radio_group = Some(group.into());
        self.radio_selected = selected;
        self
    }

    pub fn has_submenu(&self) -> bool {
        !self.children.is_empty()
    }

    pub fn is_selectable(&self) -> bool {
        !self.separator && !self.disabled && !self.has_submenu()
    }

    pub fn is_highlightable(&self) -> bool {
        !self.separator
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum MenuOpenMode {
    #[default]
    LeftClick,
    RightClick,
    Both,
}

#[derive(Clone, Debug)]
pub struct DropDownMenuState {
    pub text: String,
    pub items: Vec<DropDownMenuItem>,
    pub is_open: bool,
    pub max_dropdown_rows: usize,
    pub show_chevron: bool,
    pub padding: Padding,
    pub open_mode: MenuOpenMode,
    pub selected_key: Option<String>,
    pub open_path: Vec<usize>,
    pub highlight_path: Vec<usize>,
    pub scroll_path: Vec<usize>,
}

impl Default for DropDownMenuState {
    fn default() -> Self {
        Self {
            text: String::new(),
            items: Vec::new(),
            is_open: false,
            max_dropdown_rows: 8,
            show_chevron: true,
            padding: Padding::default(),
            open_mode: MenuOpenMode::LeftClick,
            selected_key: None,
            open_path: Vec::new(),
            highlight_path: vec![0],
            scroll_path: vec![0],
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct MenuRenderInfo {
    trigger_outer: Rect,
    trigger_content: Rect,
    popups: [Option<PopupListRenderInfo>; 8],
    levels: usize,
}

#[derive(Clone, Debug)]
pub struct DropDownMenu<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: DropDownMenuState,
    chrome: ControlChrome<Id>,
    overlay_border: ComponentBorder<()>,
    size_constraint: SizeConstraint,
    focused: bool,
    hovered: bool,
    theme_binding: ThemeBinding,
    theme_scope: ThemeScope,
    popup_anchor: Option<Rect>,
    submenu_close_deadline: Option<(usize, Instant)>,
}

impl<Id: Clone + Eq + Hash + 'static> DropDownMenu<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: DropDownMenuState::default(),
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.menu.border"),
            overlay_border: ComponentBorder::from_style(BorderStyle::new()),
            size_constraint: SizeConstraint::default(),
            focused: false,
            hovered: false,
            theme_binding: ThemeBinding::default(),
            theme_scope: ThemeScope::new("system.menu"),
            popup_anchor: None,
            submenu_close_deadline: None,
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

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.state.text = text.into();
        self
    }

    pub fn with_items(mut self, items: Vec<DropDownMenuItem>) -> Self {
        self.state.items = items;
        reset_navigation(&mut self.state);
        self
    }

    pub fn with_max_rows(mut self, rows: usize) -> Self {
        self.state.max_dropdown_rows = rows.max(1);
        self
    }

    pub fn with_show_chevron(mut self, show: bool) -> Self {
        self.state.show_chevron = show;
        self
    }

    pub fn with_open_mode(mut self, mode: MenuOpenMode) -> Self {
        self.state.open_mode = mode;
        self
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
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

    pub fn with_overlay_border_type(
        mut self,
        border_type: BorderType,
        propagation: BorderPropagation,
    ) -> Self {
        if !matches!(propagation, BorderPropagation::OnlyInherited) {
            self.overlay_border.set_visual(
                self.overlay_border
                    .visual()
                    .clone()
                    .with_border_type(border_type),
            );
        }
        self
    }

    pub fn open_at(&mut self, anchor: Rect) {
        self.popup_anchor = Some(anchor);
        self.state.is_open = true;
        reset_navigation(&mut self.state);
    }

    pub fn close_menu(&mut self) {
        self.state.is_open = false;
        self.popup_anchor = None;
        self.state.open_path.clear();
        self.submenu_close_deadline = None;
    }

    fn apply_theme_to_self(&mut self, theme: Theme) {
        let trigger_border_type = self.theme_scope.text_or(&theme, "border.type", "rounded");
        let trigger_border_style = self.theme_scope.style_or(
            &theme,
            "border.default",
            Style::default().fg(theme.fgbg_or_default(crate::themes::THEME_BORDER).fg),
        );
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_style(trigger_border_style)
                .with_border_type(BorderType::from_theme_value(&trigger_border_type)),
        );
        let overlay_border_type =
            self.theme_scope
                .text_or(&theme, "dropdown.border.type", "rounded");
        let overlay_border_style = self.theme_scope.style_or(
            &theme,
            "dropdown.border.default",
            Style::default().fg(theme.fgbg_or_default(crate::themes::THEME_BORDER).fg),
        );
        self.overlay_border.set_visual(
            self.overlay_border
                .visual()
                .clone()
                .with_style(overlay_border_style)
                .with_border_type(BorderType::from_theme_value(&overlay_border_type)),
        );
    }

    fn trigger_style(&self, theme: &Theme) -> Style {
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let state = if self.focused {
            "focus"
        } else if self.hovered {
            "highlighted"
        } else {
            "default"
        };
        self.theme_scope
            .style_or(theme, state, Style::default().fg(normal.fg).bg(normal.bg))
    }

    fn icon_style(&self, theme: &Theme, fallback: Style) -> Style {
        let state = if self.focused {
            "icon.focus"
        } else if self.hovered {
            "icon.highlighted"
        } else {
            "icon.default"
        };
        self.theme_scope.style_or(theme, state, fallback)
    }

    fn item_style(&self, theme: &Theme) -> Style {
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        self.theme_scope.style_or(
            theme,
            "item.default",
            Style::default().fg(normal.fg).bg(normal.bg),
        )
    }

    fn item_highlight_style(&self, theme: &Theme) -> Style {
        let primary = theme.fgbg_or_default(THEME_PRIMARY);
        self.theme_scope.style_or(
            theme,
            "item.highlighted",
            Style::default()
                .fg(primary.fg)
                .bg(primary.bg)
                .add_modifier(Modifier::BOLD),
        )
    }

    fn item_disabled_style(&self, theme: &Theme) -> Style {
        self.theme_scope
            .style_or(theme, "item.disabled", self.item_style(theme))
    }

    fn item_separator_style(&self, theme: &Theme) -> Style {
        self.theme_scope
            .style_or(theme, "item.separator", self.item_style(theme))
    }

    fn checkbox_glyph(&self, theme: &Theme, checked: bool) -> String {
        if checked {
            self.theme_scope
                .text_or(theme, "item.checkbox.checked.glyph", "\u{2611}")
        } else {
            self.theme_scope
                .text_or(theme, "item.checkbox.unchecked.glyph", "\u{2610}")
        }
    }

    fn radio_glyph(&self, theme: &Theme, selected: bool) -> String {
        if selected {
            self.theme_scope
                .text_or(theme, "item.radio.selected.glyph", "\u{25C9}")
        } else {
            self.theme_scope
                .text_or(theme, "item.radio.unselected.glyph", "\u{25EF}")
        }
    }

    fn submenu_close_delay(&self, theme: &Theme) -> Duration {
        let ms = self
            .theme_scope
            .resolve_value(theme, "submenu.dismiss.delay_ms")
            .and_then(|value| match value {
                crate::themes::ThemeValue::U16(value) => Some(value as u64),
                _ => None,
            })
            .unwrap_or(180);
        Duration::from_millis(ms)
    }

    fn icon_glyph(&self, theme: &Theme) -> String {
        if !self.state.show_chevron {
            return String::new();
        }
        if self.state.is_open {
            self.theme_scope
                .text_or(theme, "icon.open.glyph", "\u{25BE}")
        } else {
            self.theme_scope
                .text_or(theme, "icon.closed.glyph", "\u{25B8}")
        }
    }

    fn submenu_glyph(&self, theme: &Theme) -> String {
        self.theme_scope
            .text_or(theme, "item.submenu.glyph", "\u{25B8}")
    }

    fn anchor_outer(&self, area: Rect, border: &BorderStyle) -> Rect {
        self.popup_anchor.unwrap_or_else(|| {
            let outer = inset_rect(area, self.state.padding.margin);
            if border.has_border() {
                outer
            } else {
                Rect::new(outer.x, outer.y, outer.width.max(1), outer.height.max(1))
            }
        })
    }

    fn measure_render(&self, area: Rect, frame_area: Rect, border: &BorderStyle) -> MenuRenderInfo {
        let trigger_outer = inset_rect(area, self.state.padding.margin);
        let trigger_content = if border.has_border() {
            border
                .content_area_with_title(trigger_outer, self.chrome.border().title_text().is_some())
                .map(|inner| inset_rect(inner, self.state.padding.padding))
                .unwrap_or_default()
        } else {
            inset_rect(trigger_outer, self.state.padding.padding)
        };
        let mut info = MenuRenderInfo {
            trigger_outer,
            trigger_content,
            popups: [None, None, None, None, None, None, None, None],
            levels: 0,
        };
        if !self.state.is_open {
            return info;
        }
        let root_width = popup_width(
            self.items_at_level(0),
            &self.submenu_glyph(&Theme::default()),
        );
        let root_popup = measure_popup_list(
            self.anchor_outer(area, border),
            frame_area,
            border.has_border() && self.popup_anchor.is_none(),
            &PopupListStyle {
                border: self.overlay_border.clone(),
            },
            root_width,
            self.items_at_level(0).len(),
            self.state.max_dropdown_rows,
        );
        info.popups[0] = Some(root_popup);
        info.levels = 1;

        let mut current_popup = root_popup;
        for level in 0..self.state.open_path.len() {
            if level + 1 >= info.popups.len() {
                break;
            }
            let Some(parent_row) = row_rect_at(
                &current_popup,
                self.scroll_at(level),
                self.state.open_path[level],
            ) else {
                break;
            };
            let items = self.items_at_level(level + 1);
            if items.is_empty() {
                break;
            }
            let submenu = measure_submenu_popup(
                parent_row,
                frame_area,
                &self.overlay_border,
                popup_width(items, &self.submenu_glyph(&Theme::default())),
                items.len(),
                self.state.max_dropdown_rows,
            );
            info.popups[level + 1] = Some(submenu);
            info.levels = level + 2;
            current_popup = submenu;
        }
        info
    }

    fn items_at_level(&self, level: usize) -> &[DropDownMenuItem] {
        let mut items = self.state.items.as_slice();
        for depth in 0..level {
            let Some(index) = self.state.open_path.get(depth).copied() else {
                return &[];
            };
            let Some(item) = items.get(index) else {
                return &[];
            };
            items = item.children.as_slice();
        }
        items
    }

    fn highlight_at(&self, level: usize) -> usize {
        self.state.highlight_path.get(level).copied().unwrap_or(0)
    }

    fn scroll_at(&self, level: usize) -> usize {
        self.state.scroll_path.get(level).copied().unwrap_or(0)
    }

    fn set_highlight(&mut self, level: usize, index: usize) {
        if self.state.highlight_path.len() <= level {
            self.state.highlight_path.resize(level + 1, 0);
        }
        if self.state.scroll_path.len() <= level {
            self.state.scroll_path.resize(level + 1, 0);
        }
        self.state.highlight_path[level] = index;
        let items = self.items_at_level(level).to_vec();
        ensure_visible_level(&mut self.state, &items, level);
    }

    fn open_highlighted_submenu(&mut self, level: usize) -> bool {
        let items = self.items_at_level(level).to_vec();
        let index = self.highlight_at(level);
        let Some(item) = items.get(index) else {
            return false;
        };
        if item.children.is_empty() {
            return false;
        }
        if self.state.open_path.len() > level {
            self.state.open_path[level] = index;
            self.state.open_path.truncate(level + 1);
        } else {
            self.state.open_path.push(index);
        }
        self.state.highlight_path.truncate(level + 1);
        self.state.scroll_path.truncate(level + 1);
        let child_index = first_highlightable_index(item.children.as_slice()).unwrap_or(0);
        self.state.highlight_path.push(child_index);
        self.state.scroll_path.push(0);
        ensure_visible_level(&mut self.state, item.children.as_slice(), level + 1);
        true
    }

    fn close_submenu_level(&mut self, level: usize) -> bool {
        if self.state.open_path.len() <= level {
            return false;
        }
        self.state.open_path.truncate(level);
        self.state.highlight_path.truncate(level + 1);
        self.state.scroll_path.truncate(level + 1);
        true
    }

    fn select_highlighted(&mut self, level: usize, bus: &mut EventBus) -> bool
    where
        Id: Into<CoreId>,
    {
        let items = self.items_at_level(level).to_vec();
        let index = self.highlight_at(level);
        let Some(item) = items.get(index) else {
            return false;
        };
        if item.separator || item.disabled {
            return false;
        }
        if item.has_submenu() {
            return self.open_highlighted_submenu(level);
        }
        let path = self.path_to_item(level, index);
        update_item_selection(&mut self.state.items, &path);
        self.state.selected_key = Some(item.key.clone());
        bus.publish(UiAction::ComponentEvent {
            component: UiComponentType::Menu,
            id: self.id.clone().into(),
            event: UiComponentEvent::Select,
            payload: UiActionPayload::default()
                .with_index(index)
                .with_key(item.key.clone())
                .with_value(item.value.clone()),
        });
        self.close_with_bus(bus);
        true
    }

    fn path_to_item(&self, level: usize, index: usize) -> Vec<usize> {
        let mut path = self
            .state
            .open_path
            .iter()
            .copied()
            .take(level)
            .collect::<Vec<_>>();
        path.push(index);
        path
    }

    fn close_with_bus(&mut self, bus: &mut EventBus)
    where
        Id: Into<CoreId>,
    {
        if self.state.is_open {
            self.close_menu();
            bus.publish(UiAction::ComponentEvent {
                component: UiComponentType::Popup,
                id: self.id.clone().into(),
                event: UiComponentEvent::Closed,
                payload: UiActionPayload::default(),
            });
        }
    }

    fn move_highlight(&mut self, level: usize, delta: i32) -> bool {
        let items = self.items_at_level(level).to_vec();
        if items.is_empty() {
            return false;
        }
        let start = self.highlight_at(level);
        if let Some(next) = next_highlightable_index(&items, start, delta) {
            self.set_highlight(level, next);
            if self.state.open_path.len() > level {
                self.state.open_path.truncate(level);
                self.state.highlight_path.truncate(level + 1);
                self.state.scroll_path.truncate(level + 1);
            }
            true
        } else {
            false
        }
    }

    fn handle_popup_mouse_move(
        &mut self,
        info: &MenuRenderInfo,
        column: u16,
        row: u16,
        theme: &Theme,
        bus: &mut EventBus,
    ) -> Option<EventResult>
    where
        Id: Into<CoreId>,
    {
        for level in 0..info.levels {
            let Some(popup) = info.popups[level] else {
                continue;
            };
            if let Some(index) = popup_index_from_point(
                popup,
                self.scroll_at(level),
                self.items_at_level(level).len(),
                column,
                row,
            ) {
                self.set_highlight(level, index);
                let items = self.items_at_level(level).to_vec();
                if let Some(item) = items.get(index) {
                    if item.has_submenu() {
                        self.submenu_close_deadline = None;
                        self.open_highlighted_submenu(level);
                    } else if self.state.open_path.len() > level {
                        self.submenu_close_deadline =
                            Some((level, Instant::now() + self.submenu_close_delay(theme)));
                    }
                    bus.publish(UiAction::ComponentEvent {
                        component: UiComponentType::Popup,
                        id: self.id.clone().into(),
                        event: UiComponentEvent::HighlightChanged,
                        payload: UiActionPayload::default()
                            .with_index(index)
                            .with_key(item.key.clone())
                            .with_value(item.value.clone()),
                    });
                }
                return Some(EventResult::Handled);
            }
        }
        if let Some((level, deadline)) = self.submenu_close_deadline
            && Instant::now() >= deadline
        {
            self.close_submenu_level(level);
            self.submenu_close_deadline = None;
            return Some(EventResult::Handled);
        }
        None
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for DropDownMenu<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for DropDownMenu<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme.clone());
            self.theme_binding.set_merged_theme(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for DropDownMenu<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> HandleEvent for DropDownMenu<Id> {
    fn handles_pointer(&self, area: Rect, column: u16, row: u16) -> bool {
        let mut resolved = self.clone();
        let theme = resolved.theme_binding.resolve(&Theme::default());
        resolved.apply_theme_to_self(theme.clone());
        let border = resolved
            .chrome
            .resolved_visual(&theme, resolved.focused, resolved.hovered);
        let info = resolved.measure_render(area, terminal_frame_area(area), &border);
        point_in_rect(column, row, area)
            || (0..info.levels).any(|level| {
                info.popups[level].is_some_and(|popup| point_inside_popup(popup, column, row))
            })
    }

    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        let theme = self.theme_binding.resolve(&Theme::default());
        self.apply_theme_to_self(theme.clone());
        let border = self
            .chrome
            .resolved_visual(&theme, self.focused, self.hovered);
        let info = self.measure_render(area, terminal_frame_area(area), &border);
        match event {
            UiRawEvent::Activate => {
                self.open_at(info.trigger_outer);
                EventResult::Handled
            }
            UiRawEvent::KeyPress(KeyEvent { code, .. }) => {
                if !self.focused {
                    return EventResult::Bubble;
                }
                let level = self.state.highlight_path.len().saturating_sub(1);
                match code {
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        if self.state.is_open {
                            if self.select_highlighted(level, bus) {
                                EventResult::Handled
                            } else {
                                EventResult::Bubble
                            }
                        } else {
                            self.open_at(info.trigger_outer);
                            EventResult::Handled
                        }
                    }
                    KeyCode::Up if self.state.is_open => {
                        self.move_highlight(level, -1);
                        EventResult::Handled
                    }
                    KeyCode::Down if self.state.is_open => {
                        self.move_highlight(level, 1);
                        EventResult::Handled
                    }
                    KeyCode::Right if self.state.is_open => {
                        self.open_highlighted_submenu(level);
                        EventResult::Handled
                    }
                    KeyCode::Left if self.state.is_open => {
                        if level > 0 {
                            self.close_submenu_level(level - 1);
                            EventResult::Handled
                        } else {
                            EventResult::Bubble
                        }
                    }
                    KeyCode::Esc if self.state.is_open => {
                        self.close_with_bus(bus);
                        EventResult::Handled
                    }
                    KeyCode::Char(ch) if self.state.is_open => {
                        let level = self.state.highlight_path.len().saturating_sub(1);
                        if let Some(index) = accelerator_index(self.items_at_level(level), ch) {
                            self.set_highlight(level, index);
                            let _ = self.select_highlighted(level, bus);
                            EventResult::Handled
                        } else {
                            EventResult::Bubble
                        }
                    }
                    _ => EventResult::Bubble,
                }
            }
            UiRawEvent::MouseMove { column, row } => {
                self.hovered = point_in_rect(column, row, area);
                if self.state.is_open
                    && let Some(result) =
                        self.handle_popup_mouse_move(&info, column, row, &theme, bus)
                {
                    return result;
                }
                if self.hovered {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseDown { column, row } | UiRawEvent::MouseDownRight { column, row } => {
                let right_click = matches!(event, UiRawEvent::MouseDownRight { .. });
                if self.state.is_open {
                    for level in 0..info.levels {
                        let Some(popup) = info.popups[level] else {
                            continue;
                        };
                        if let Some(index) = popup_index_from_point(
                            popup,
                            self.scroll_at(level),
                            self.items_at_level(level).len(),
                            column,
                            row,
                        ) {
                            self.set_highlight(level, index);
                            let items = self.items_at_level(level).to_vec();
                            if let Some(item) = items.get(index) {
                                if item.has_submenu() {
                                    self.open_highlighted_submenu(level);
                                    return EventResult::Handled;
                                }
                                if item.is_selectable() {
                                    self.select_highlighted(level, bus);
                                    return EventResult::Handled;
                                }
                            }
                            return EventResult::Handled;
                        }
                    }
                }
                let open_mode_match = if right_click {
                    matches!(
                        self.state.open_mode,
                        MenuOpenMode::RightClick | MenuOpenMode::Both
                    )
                } else {
                    matches!(
                        self.state.open_mode,
                        MenuOpenMode::LeftClick | MenuOpenMode::Both
                    )
                };
                if point_in_rect(column, row, area) && open_mode_match {
                    self.open_at(Rect::new(column, row, 1, 1));
                    return EventResult::Handled;
                }
                if self.state.is_open {
                    self.close_with_bus(bus);
                }
                EventResult::Bubble
            }
            UiRawEvent::ScrollUp { .. } if self.state.is_open => {
                let level = self.state.highlight_path.len().saturating_sub(1);
                if self.state.scroll_path.len() <= level {
                    self.state.scroll_path.resize(level + 1, 0);
                }
                self.state.scroll_path[level] = self.state.scroll_path[level].saturating_sub(1);
                EventResult::Handled
            }
            UiRawEvent::ScrollDown { .. } if self.state.is_open => {
                let level = self.state.highlight_path.len().saturating_sub(1);
                if self.state.scroll_path.len() <= level {
                    self.state.scroll_path.resize(level + 1, 0);
                }
                let max_scroll = self
                    .items_at_level(level)
                    .len()
                    .saturating_sub(self.state.max_dropdown_rows.max(1));
                self.state.scroll_path[level] = self.state.scroll_path[level]
                    .saturating_add(1)
                    .min(max_scroll);
                EventResult::Handled
            }
            _ => EventResult::Bubble,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for DropDownMenu<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let mut resolved = self.clone();
        let theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(theme.clone());
        let border = resolved
            .chrome
            .resolved_visual(&theme, resolved.focused, resolved.hovered);
        let trigger_style = resolved.trigger_style(&theme);
        let icon_style = resolved.icon_style(&theme, trigger_style);
        let info = resolved.measure_render(area, terminal_frame_area(area), &border);

        if border.has_border() {
            let _ = border
                .clone()
                .with_title(self.chrome.border().title_text().unwrap_or(""))
                .render(frame, info.trigger_outer);
        }

        if info.trigger_content.width > 0 && info.trigger_content.height > 0 {
            let icon = resolved.icon_glyph(&theme);
            let reserved = if icon.is_empty() { 0 } else { 2 };
            let text_width = info.trigger_content.width.saturating_sub(reserved) as usize;
            let clipped = clip_to_width(&resolved.state.text, text_width);
            let mut spans = vec![Span::styled(
                format!(
                    "{}{}",
                    clipped,
                    " ".repeat(text_width.saturating_sub(screen_width(&clipped)))
                ),
                trigger_style,
            )];
            if !icon.is_empty() {
                spans.push(Span::styled(" ", trigger_style));
                spans.push(Span::styled(icon, icon_style));
            }
            frame.render_widget(Paragraph::new(Line::from(spans)), info.trigger_content);
        }

        if !self.state.is_open {
            return;
        }

        let item_style = resolved.item_style(&theme);
        let highlight_style = resolved.item_highlight_style(&theme);
        let disabled_style = resolved.item_disabled_style(&theme);
        let separator_style = resolved.item_separator_style(&theme);
        let submenu_glyph = resolved.submenu_glyph(&theme);

        for level in 0..info.levels {
            let Some(popup) = info.popups[level] else {
                continue;
            };
            let items = resolved.items_at_level(level);
            draw_popup_list(
                frame,
                popup,
                border.has_border() && resolved.popup_anchor.is_none(),
                &PopupListStyle {
                    border: resolved.overlay_border.clone(),
                },
                popup_width(items, &submenu_glyph) as usize,
                items.len(),
                resolved.scroll_at(level),
                |index, row_w| {
                    let item = &items[index];
                    if item.separator {
                        return Line::from(Span::styled(
                            "\u{2500}".repeat(row_w.max(1)),
                            separator_style,
                        ));
                    }
                    let style = if index == resolved.highlight_at(level) {
                        if item.disabled {
                            disabled_style
                        } else {
                            highlight_style
                        }
                    } else if item.disabled {
                        disabled_style
                    } else {
                        item_style
                    };
                    let marker = if let Some(checked) = item.checked {
                        resolved.checkbox_glyph(&theme, checked)
                    } else if item.radio_group.is_some() {
                        resolved.radio_glyph(&theme, item.radio_selected)
                    } else {
                        String::new()
                    };
                    let accelerator = item
                        .accelerator
                        .map(|value| value.to_ascii_uppercase().to_string())
                        .unwrap_or_default();
                    let submenu = if item.has_submenu() {
                        submenu_glyph.as_str()
                    } else {
                        ""
                    };
                    let marker_reserved = if marker.is_empty() {
                        0
                    } else {
                        screen_width(&marker) + 1
                    };
                    let accelerator_reserved = if accelerator.is_empty() {
                        0
                    } else {
                        screen_width(&accelerator) + 2
                    };
                    let submenu_reserved = if submenu.is_empty() { 0 } else { 2 };
                    let reserved = marker_reserved + accelerator_reserved + submenu_reserved;
                    let text_width = row_w.saturating_sub(reserved);
                    let clipped = clip_to_width(&item.value, text_width);
                    let mut spans = Vec::new();
                    if !marker.is_empty() {
                        spans.push(Span::styled(marker, style));
                        spans.push(Span::styled(" ".to_string(), style));
                    }
                    spans.push(Span::styled(
                        format!(
                            "{}{}",
                            clipped,
                            " ".repeat(text_width.saturating_sub(screen_width(&clipped)))
                        ),
                        style,
                    ));
                    if !accelerator.is_empty() {
                        spans.push(Span::styled("  ".to_string(), style));
                        spans.push(Span::styled(accelerator, style));
                    }
                    if !submenu.is_empty() {
                        spans.push(Span::styled(" ", style));
                        spans.push(Span::styled(submenu.to_string(), style));
                    }
                    Line::from(spans)
                },
            );
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for DropDownMenu<Id> {
    fn size_hint(&self) -> SizeHint {
        let text_width = screen_width(&self.state.text).min(u16::MAX as usize) as u16;
        let width = text_width
            .saturating_add(if self.state.show_chevron { 2 } else { 0 })
            .saturating_add(self.state.padding.padding.left)
            .saturating_add(self.state.padding.padding.right)
            .max(6);
        let height = if self.chrome.visual().has_border() {
            3
        } else {
            1
        };
        SizeHint::fixed(
            self.size_constraint
                .apply_to(ComponentSize::new(width, height)),
        )
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for DropDownMenu<Id> {
    fn value(&self) -> crate::traits::ComponentValue {
        crate::traits::ComponentValue::Text(self.state.selected_key.clone().unwrap_or_default())
    }
}

impl<Id: Clone + Eq + Hash + 'static> SetValue for DropDownMenu<Id> {
    fn set_value(&mut self, value: crate::traits::ComponentValue) -> bool {
        let crate::traits::ComponentValue::Text(target) = value else {
            return false;
        };
        if set_selected_recursive(&self.state.items, &target, &mut self.state.highlight_path) {
            self.state.selected_key = Some(target);
            true
        } else {
            false
        }
    }
}

fn popup_width(items: &[DropDownMenuItem], submenu_glyph: &str) -> u16 {
    let glyph_extra = if submenu_glyph.is_empty() { 0 } else { 2 };
    items
        .iter()
        .map(|item| {
            if item.separator {
                1
            } else {
                let marker_extra = if item.checked.is_some() || item.radio_group.is_some() {
                    2
                } else {
                    0
                };
                let accel_extra = item.accelerator.map(|_| 3u16).unwrap_or(0);
                screen_width(&item.value).min(u16::MAX as usize) as u16
                    + marker_extra
                    + accel_extra
                    + if item.has_submenu() { glyph_extra } else { 0 }
            }
        })
        .max()
        .unwrap_or(0)
        .saturating_add(2)
        .max(4)
}

fn reset_navigation(state: &mut DropDownMenuState) {
    state.open_path.clear();
    state.scroll_path = vec![0];
    state.highlight_path = vec![first_highlightable_index(&state.items).unwrap_or(0)];
    let cloned = state.items.clone();
    ensure_visible_level(state, &cloned, 0);
}

fn ensure_visible_level(state: &mut DropDownMenuState, items: &[DropDownMenuItem], level: usize) {
    if state.highlight_path.len() <= level {
        return;
    }
    if state.scroll_path.len() <= level {
        state.scroll_path.resize(level + 1, 0);
    }
    let window = state.max_dropdown_rows.max(1);
    let highlight = state.highlight_path[level];
    let scroll = &mut state.scroll_path[level];
    if highlight < *scroll {
        *scroll = highlight;
    } else if highlight >= scroll.saturating_add(window) {
        *scroll = highlight.saturating_add(1).saturating_sub(window);
    }
    let max_scroll = items.len().saturating_sub(window);
    *scroll = (*scroll).min(max_scroll);
}

fn first_highlightable_index(items: &[DropDownMenuItem]) -> Option<usize> {
    items.iter().position(DropDownMenuItem::is_highlightable)
}

fn next_highlightable_index(items: &[DropDownMenuItem], start: usize, delta: i32) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let mut index = start as i32;
    loop {
        index += delta;
        if index < 0 || index >= items.len() as i32 {
            return None;
        }
        if items[index as usize].is_highlightable() {
            return Some(index as usize);
        }
    }
}

fn accelerator_index(items: &[DropDownMenuItem], accelerator: char) -> Option<usize> {
    let target = accelerator.to_ascii_lowercase();
    items.iter().position(|item| {
        item.accelerator
            .map(|value| value.to_ascii_lowercase() == target)
            .unwrap_or(false)
    })
}

fn measure_submenu_popup(
    parent_row: Rect,
    frame_area: Rect,
    overlay_border: &ComponentBorder<()>,
    desired_width: u16,
    item_count: usize,
    max_rows: usize,
) -> PopupListRenderInfo {
    if item_count == 0 {
        return PopupListRenderInfo::default();
    }
    let desired_h = (item_count.min(max_rows.max(1)) + 2) as u16;
    let right_x = parent_row.x.saturating_add(parent_row.width);
    let width = desired_width.max(4);
    let right_space = frame_area
        .x
        .saturating_add(frame_area.width)
        .saturating_sub(right_x);
    let left_space = parent_row.x.saturating_sub(frame_area.x);
    let outer_x = if right_space >= width || right_space >= left_space {
        right_x
    } else {
        parent_row.x.saturating_sub(width)
    };
    let max_height = frame_area
        .y
        .saturating_add(frame_area.height)
        .saturating_sub(parent_row.y)
        .max(3);
    let outer_h = desired_h.min(max_height);
    let outer = Rect::new(outer_x, parent_row.y, width, outer_h);
    PopupListRenderInfo {
        outer: Some(outer),
        content: overlay_border.content_area(outer, overlay_border.visual()),
        attached_below: false,
    }
}

fn row_rect_at(info: &PopupListRenderInfo, scroll: usize, index: usize) -> Option<Rect> {
    let content = info.content?;
    if index < scroll {
        return None;
    }
    let row = index - scroll;
    if row >= content.height as usize {
        return None;
    }
    Some(Rect::new(
        content.x,
        content.y.saturating_add(row as u16),
        content.width,
        1,
    ))
}

fn set_selected_recursive(
    items: &[DropDownMenuItem],
    key: &str,
    highlight_path: &mut Vec<usize>,
) -> bool {
    for (index, item) in items.iter().enumerate() {
        if item.key == key && item.is_selectable() {
            highlight_path.clear();
            highlight_path.push(index);
            return true;
        }
        if set_selected_recursive(&item.children, key, highlight_path) {
            highlight_path.insert(0, index);
            return true;
        }
    }
    false
}

fn update_item_selection(items: &mut [DropDownMenuItem], path: &[usize]) {
    if path.is_empty() {
        return;
    }
    let index = path[0];
    if index >= items.len() {
        return;
    }
    if path.len() == 1 {
        if let Some(checked) = items[index].checked.as_mut() {
            *checked = !*checked;
        }
        if let Some(group) = items[index].radio_group.clone() {
            for item in items.iter_mut() {
                if item.radio_group.as_ref() == Some(&group) {
                    item.radio_selected = false;
                }
            }
            items[index].radio_selected = true;
        }
        return;
    }
    update_item_selection(&mut items[index].children, &path[1..]);
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

fn terminal_frame_area(fallback: Rect) -> Rect {
    if let Ok((width, height)) = crossterm::terminal::size() {
        Rect::new(
            0,
            0,
            width.max(fallback.x.saturating_add(fallback.width)),
            height.max(fallback.y.saturating_add(fallback.height)),
        )
    } else {
        fallback
    }
}
