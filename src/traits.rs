use std::any::Any;
use std::collections::{HashMap, HashSet};

use crate::system::{EventBus, Id, SharedUiLogger};
use crate::themes::Theme;
use crossterm::event::KeyEvent;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ComponentSize {
    pub width: u16,
    pub height: u16,
}

impl ComponentSize {
    pub fn new(width: u16, height: u16) -> Self {
        Self { width, height }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SizeHint {
    pub min: ComponentSize,
    pub preferred: ComponentSize,
    pub max: Option<ComponentSize>,
}

impl SizeHint {
    pub const fn new(
        min: ComponentSize,
        preferred: ComponentSize,
        max: Option<ComponentSize>,
    ) -> Self {
        Self {
            min,
            preferred,
            max,
        }
    }

    pub const fn fixed(size: ComponentSize) -> Self {
        Self {
            min: size,
            preferred: size,
            max: Some(size),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SizeConstraint {
    pub width: Option<u16>,
    pub height: Option<u16>,
}

impl SizeConstraint {
    pub fn new(width: Option<u16>, height: Option<u16>) -> Self {
        Self { width, height }
    }

    pub fn with_width(mut self, width: u16) -> Self {
        self.width = Some(width);
        self
    }

    pub fn with_height(mut self, height: u16) -> Self {
        self.height = Some(height);
        self
    }

    pub fn apply_to(self, size: ComponentSize) -> ComponentSize {
        ComponentSize::new(
            self.width.unwrap_or(size.width).max(1),
            self.height.unwrap_or(size.height).max(1),
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BoxSet {
    pub top: u16,
    pub bottom: u16,
    pub left: u16,
    pub right: u16,
}

impl BoxSet {
    pub fn new(x1: u16, x2: u16, y1: u16, y2: u16) -> Self {
        Self {
            top: x1,
            bottom: x2,
            left: y1,
            right: y2,
        }
    }

    pub fn get_horizontal_size(&self) -> u16 {
        self.top + self.bottom
    }

    pub fn get_vertical_size(&self) -> u16 {
        self.left + self.right
    }

    pub fn get_left(&self) -> u16 {
        self.left
    }

    pub fn get_right(&self) -> u16 {
        self.right
    }

    pub fn get_top(&self) -> u16 {
        self.top
    }

    pub fn get_bottom(&self) -> u16 {
        self.bottom
    }

    pub fn is_empty(&self) -> bool {
        self.top == 0 && self.bottom == 0 && self.left == 0 && self.right == 0
    }

    pub fn is_horizontal_set(&self) -> bool {
        self.left != 0 || self.right != 0
    }

    pub fn is_vertical_set(&self) -> bool {
        self.top != 0 || self.bottom != 0
    }
}

pub struct ComponentContext {
    pub theme: Theme,
    pub horizontal_gradient: Option<HorizontalGradient>,
    pub logger: Option<SharedUiLogger>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HorizontalGradient {
    pub area: Rect,
    pub start: Color,
    pub end: Color,
}

impl ComponentContext {
    pub fn new(theme: Theme) -> Self {
        Self {
            theme,
            horizontal_gradient: None,
            logger: None,
        }
    }

    pub fn with_theme(self, theme: Theme) -> Self {
        Self {
            theme,
            horizontal_gradient: self.horizontal_gradient,
            logger: self.logger,
        }
    }

    pub fn with_horizontal_gradient(mut self, gradient: HorizontalGradient) -> Self {
        self.horizontal_gradient = Some(gradient);
        self
    }

    pub fn with_logger(mut self, logger: SharedUiLogger) -> Self {
        self.logger = Some(logger);
        self
    }

    pub fn with_logger_handle(mut self, logger: Option<SharedUiLogger>) -> Self {
        self.logger = logger;
        self
    }
}

impl Clone for ComponentContext {
    fn clone(&self) -> Self {
        Self {
            theme: self.theme.clone(),
            horizontal_gradient: self.horizontal_gradient,
            logger: self.logger.clone(),
        }
    }
}

impl std::fmt::Debug for ComponentContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ComponentContext")
            .field("theme", &self.theme)
            .field("horizontal_gradient", &self.horizontal_gradient)
            .field("logger", &self.logger.as_ref().map(|_| "Some(UiLogger)"))
            .finish()
    }
}

pub fn paint_horizontal_gradient_background(
    buf: &mut Buffer,
    area: Rect,
    gradient: HorizontalGradient,
    fallback: Color,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    for y in area.y..area.y.saturating_add(area.height) {
        for x in area.x..area.x.saturating_add(area.width) {
            let bg = if x >= gradient.area.x
                && x < gradient.area.x.saturating_add(gradient.area.width)
                && gradient.area.width > 0
            {
                gradient_color_at(
                    gradient.start,
                    gradient.end,
                    x.saturating_sub(gradient.area.x),
                    gradient.area.width,
                )
            } else {
                fallback
            };
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_bg(bg);
            }
        }
    }
}

pub fn gradient_color_at(start: Color, end: Color, index: u16, width: u16) -> Color {
    if width <= 1 {
        return start;
    }
    let (sr, sg, sb) = color_to_rgb(start);
    let (er, eg, eb) = color_to_rgb(end);
    let t = index as f32 / (width.saturating_sub(1)) as f32;
    Color::Rgb(lerp_u8(sr, er, t), lerp_u8(sg, eg, t), lerp_u8(sb, eb, t))
}

fn lerp_u8(start: u8, end: u8, t: f32) -> u8 {
    (start as f32 + (end as f32 - start as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn color_to_rgb(color: Color) -> (u8, u8, u8) {
    match color {
        Color::Reset => (0, 0, 0),
        Color::Black => (0, 0, 0),
        Color::Red => (205, 49, 49),
        Color::Green => (13, 188, 121),
        Color::Yellow => (229, 229, 16),
        Color::Blue => (36, 114, 200),
        Color::Magenta => (188, 63, 188),
        Color::Cyan => (17, 168, 205),
        Color::Gray => (229, 229, 229),
        Color::DarkGray => (102, 102, 102),
        Color::LightRed => (241, 76, 76),
        Color::LightGreen => (35, 209, 139),
        Color::LightYellow => (245, 245, 67),
        Color::LightBlue => (59, 142, 234),
        Color::LightMagenta => (214, 112, 214),
        Color::LightCyan => (41, 184, 219),
        Color::White => (255, 255, 255),
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Indexed(i) => indexed_color_to_rgb(i),
    }
}

fn indexed_color_to_rgb(index: u8) -> (u8, u8, u8) {
    match index {
        0 => (0, 0, 0),
        1 => (128, 0, 0),
        2 => (0, 128, 0),
        3 => (128, 128, 0),
        4 => (0, 0, 128),
        5 => (128, 0, 128),
        6 => (0, 128, 128),
        7 => (192, 192, 192),
        8 => (128, 128, 128),
        9 => (255, 0, 0),
        10 => (0, 255, 0),
        11 => (255, 255, 0),
        12 => (0, 0, 255),
        13 => (255, 0, 255),
        14 => (0, 255, 255),
        15 => (255, 255, 255),
        16..=231 => {
            let idx = index - 16;
            let r = idx / 36;
            let g = (idx % 36) / 6;
            let b = idx % 6;
            let scale = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            (scale(r), scale(g), scale(b))
        }
        232..=255 => {
            let shade = 8 + (index - 232) * 10;
            (shade, shade, shade)
        }
    }
}

impl Default for ComponentContext {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            horizontal_gradient: None,
            logger: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ThemeBindingMode {
    #[default]
    Inherit,
    Merge,
    Replace,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ThemeBinding {
    local: Option<Theme>,
    mode: ThemeBindingMode,
}

impl ThemeBinding {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_merged_theme(mut self, theme: Theme) -> Self {
        self.local = Some(theme);
        self.mode = ThemeBindingMode::Merge;
        self
    }

    pub fn with_replacement_theme(mut self, theme: Theme) -> Self {
        self.local = Some(theme);
        self.mode = ThemeBindingMode::Replace;
        self
    }

    pub fn clear(&mut self) {
        self.local = None;
        self.mode = ThemeBindingMode::Inherit;
    }

    pub fn set_merged_theme(&mut self, theme: Theme) {
        self.local = Some(theme);
        self.mode = ThemeBindingMode::Merge;
    }

    pub fn set_replacement_theme(&mut self, theme: Theme) {
        self.local = Some(theme);
        self.mode = ThemeBindingMode::Replace;
    }

    pub fn set_mode(&mut self, mode: ThemeBindingMode) {
        self.mode = mode;
    }

    pub fn mode(&self) -> ThemeBindingMode {
        self.mode
    }

    pub fn local(&self) -> Option<&Theme> {
        self.local.as_ref()
    }

    pub fn has_override(&self) -> bool {
        self.local.is_some() && !matches!(self.mode, ThemeBindingMode::Inherit)
    }

    pub fn resolve(&self, inherited: &Theme) -> Theme {
        match (self.mode, self.local.as_ref()) {
            (ThemeBindingMode::Inherit, _) | (_, None) => inherited.clone(),
            (ThemeBindingMode::Merge, Some(local)) => inherited.clone().merged_with(local),
            (ThemeBindingMode::Replace, Some(local)) => local.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ThemeOverrideSet {
    keys: HashSet<&'static str>,
}

impl ThemeOverrideSet {
    pub fn mark(&mut self, key: &'static str) {
        self.keys.insert(key);
    }

    pub fn has(&self, key: &'static str) -> bool {
        self.keys.contains(key)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComponentVisuals {
    texts: HashMap<&'static str, String>,
    styles: HashMap<&'static str, Style>,
    modifiers: HashMap<&'static str, Modifier>,
    paddings: HashMap<&'static str, BoxSet>,
}

impl ComponentVisuals {
    pub fn set_text(&mut self, key: &'static str, value: impl Into<String>) {
        self.texts.insert(key, value.into());
    }

    pub fn text(&self, key: &'static str) -> Option<&str> {
        self.texts.get(key).map(String::as_str)
    }

    pub fn set_style(&mut self, key: &'static str, value: Style) {
        self.styles.insert(key, value);
    }

    pub fn style(&self, key: &'static str) -> Option<Style> {
        self.styles.get(key).copied()
    }

    pub fn set_modifier(&mut self, key: &'static str, value: Modifier) {
        self.modifiers.insert(key, value);
    }

    pub fn modifier(&self, key: &'static str) -> Option<Modifier> {
        self.modifiers.get(key).copied()
    }

    pub fn set_padding(&mut self, key: &'static str, value: BoxSet) {
        self.paddings.insert(key, value);
    }

    pub fn padding(&self, key: &'static str) -> Option<BoxSet> {
        self.paddings.get(key).copied()
    }
}

pub trait Render {
    fn render(&self, frame: &mut Frame<'_>, area: Rect) {
        self.render_with_context(frame, area, &ComponentContext::default());
    }

    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext);
}

pub trait RenderBuffer {
    fn render_buffer(&self, area: Rect, buf: &mut Buffer) {
        self.render_buffer_with_context(area, buf, &ComponentContext::default());
    }

    fn render_buffer_with_context(&self, area: Rect, buf: &mut Buffer, ctx: &ComponentContext);
}

pub trait Click {
    fn click(&mut self);
}

#[derive(Clone, Debug, PartialEq)]
pub enum ComponentValue {
    Text(String),
    Numeric(i64),
    Decimal(f64),
    Multiple(Vec<ComponentValue>),
}

impl ComponentValue {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Numeric(value) => Some(*value as f64),
            Self::Decimal(value) => Some(*value),
            _ => None,
        }
    }
}

impl From<&str> for ComponentValue {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<String> for ComponentValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<i64> for ComponentValue {
    fn from(value: i64) -> Self {
        Self::Numeric(value)
    }
}

impl From<i32> for ComponentValue {
    fn from(value: i32) -> Self {
        Self::Numeric(value as i64)
    }
}

impl From<u16> for ComponentValue {
    fn from(value: u16) -> Self {
        Self::Numeric(value as i64)
    }
}

impl From<usize> for ComponentValue {
    fn from(value: usize) -> Self {
        Self::Numeric(value as i64)
    }
}

impl From<f64> for ComponentValue {
    fn from(value: f64) -> Self {
        Self::Decimal(value)
    }
}

pub trait SetValue {
    fn set_value(&mut self, value: ComponentValue) -> bool;
}

pub trait GetValue {
    fn value(&self) -> ComponentValue;
}

pub trait TextProperty {
    fn set_text(&mut self, text: ComponentValue) -> bool;
    fn value(&self) -> ComponentValue;
}

pub trait TitleProperty {
    fn set_title(&mut self, text: ComponentValue) -> bool;
    fn title(&self) -> ComponentValue;
}

pub trait Themed {
    fn apply_theme(&mut self, _theme: Theme) {}
    fn has_theme_override(&self) -> bool {
        false
    }
}

pub trait Focusable {
    fn set_focused(&mut self, focused: bool);
    fn can_focus(&self) -> bool {
        true
    }
    fn focus_first(&mut self) {
        self.set_focused(true);
    }
    fn focus_last(&mut self) {
        self.set_focused(true);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiRawEvent {
    Activate,
    KeyPress(KeyEvent),
    MoveUp,
    MoveDown,
    ScrollUp { column: u16, row: u16 },
    ScrollDown { column: u16, row: u16 },
    ScrollLeft { column: u16, row: u16 },
    ScrollRight { column: u16, row: u16 },
    MouseDown { column: u16, row: u16 },
    MouseDownRight { column: u16, row: u16 },
    MouseDrag { column: u16, row: u16 },
    MouseUp { column: u16, row: u16 },
    MouseMove { column: u16, row: u16 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventResult {
    /// Consumed the event and visual state changed -- redraw needed.
    Handled,
    /// Consumed the event but visual state did not change -- no redraw needed.
    HandledClean,
    /// Did not consume the event, but visual state changed -- redraw needed.
    Dirty,
    /// Did not consume the event and nothing changed.
    Bubble,
    Stop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollAxis {
    Vertical,
    Horizontal,
}

impl EventResult {
    pub fn is_consumed(self) -> bool {
        matches!(self, Self::Handled | Self::HandledClean | Self::Stop)
    }

    pub fn is_dirty(self) -> bool {
        matches!(self, Self::Handled | Self::Dirty)
    }
}

pub trait Identified<Id: Eq> {
    fn id(&self) -> &Id;
}

pub trait Component: Render {
    fn size_hint(&self) -> SizeHint;
}

pub trait Widget: Component + Focusable + HandleEvent + Themed + Any {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T> Widget for T
where
    T: Component + Focusable + HandleEvent + Themed + Any,
{
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub trait WidgetNode<Id>: Widget {
    fn widget_id(&self) -> &Id;
}

impl<T, Id> WidgetNode<Id> for T
where
    T: Widget + Identified<Id>,
    Id: Eq,
{
    fn widget_id(&self) -> &Id {
        self.id()
    }
}

pub trait HandleEvent {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult;

    fn handles_pointer(&self, area: Rect, column: u16, row: u16) -> bool {
        column >= area.x
            && column < area.x.saturating_add(area.width)
            && row >= area.y
            && row < area.y.saturating_add(area.height)
    }

    fn handle_hotkey(&mut self, _key: KeyEvent, _bus: &mut EventBus) -> EventResult {
        EventResult::Bubble
    }

    fn handle_action(&mut self, _action: &UiAction) {}

    fn drain_actions(&mut self) -> Vec<UiAction> {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SortOrder {
    #[default]
    None,
    Ascending,
    Descending,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiComponentType {
    Button,
    Label,
    Menu,
    Popup,
    Select,
    TabBand,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiComponentEvent {
    Focused,
    Blurred,
    Hovered,
    Clicked,
    RightClicked,
    DoubleClicked,
    Select,
    HighlightChanged,
    ItemCommitted,
    Closed,
    Selected,
    CloseRequested,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct UiActionPayload {
    pub text: Option<String>,
    pub key: Option<String>,
    pub value: Option<String>,
    pub index: Option<usize>,
    pub selected: Option<bool>,
    pub item_id: Option<Id>,
}

impl UiActionPayload {
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn with_index(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }

    pub fn with_selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn with_item_id(mut self, item_id: Id) -> Self {
        self.item_id = Some(item_id);
        self
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UiAction {
    SystemHitTest {
        id: Id,
        column: u16,
        row: u16,
    },
    AccordionToggled {
        id: Id,
        open: bool,
    },
    ComponentEvent {
        component: UiComponentType,
        id: Id,
        event: UiComponentEvent,
        payload: UiActionPayload,
    },
    ColorSelected {
        id: Id,
        index: usize,
        color: Color,
    },
    GlyphSelected {
        id: Id,
        codepoint: usize,
    },
    TableCellSelected {
        id: Id,
        row_id: String,
        row_index: usize,
        column_index: usize,
    },
    TableCellRightClicked {
        id: Id,
        row_id: String,
        row_index: usize,
        column_index: usize,
    },
    TableCellDoubleClicked {
        id: Id,
        row_id: String,
        row_index: usize,
        column_index: usize,
    },
    RadioChanged {
        id: Id,
        selected_index: usize,
        item_id: String,
        item_label: String,
    },
    ToggleChanged {
        id: Id,
        checked: bool,
    },
    InputChanged {
        id: Id,
        text: String,
    },
    InputSubmitted {
        id: Id,
        text: String,
    },
    ScrollUp {
        id: Id,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollPageUp {
        id: Id,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollDown {
        id: Id,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollPageDown {
        id: Id,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollLeft {
        id: Id,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollPageLeft {
        id: Id,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollRight {
        id: Id,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollPageRight {
        id: Id,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollDragStart {
        id: Id,
        axis: ScrollAxis,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollDragged {
        id: Id,
        axis: ScrollAxis,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ScrollDragEnd {
        id: Id,
        axis: ScrollAxis,
        value: usize,
        range: usize,
        page_size: usize,
    },
    ListSelectionChanged {
        id: Id,
        selected: Option<usize>,
    },
    TableSelectionChanged {
        id: Id,
        selected_rows: Vec<String>,
    },
    TableRowToggled {
        id: Id,
        row_id: String,
        expanded: bool,
    },
    TableSorted {
        id: Id,
        column_index: usize,
        sort_order: SortOrder,
    },
    TableFiltered {
        id: Id,
        column_index: usize,
        filter_text: String,
    },
    TreeSelectionChanged {
        id: Id,
        selected: Option<String>,
    },
    TreeNodeToggled {
        id: Id,
        node_id: String,
        expanded: bool,
    },
    TooltipRequested {
        id: Id,
        text: String,
        area: Rect,
        item_id: Option<String>,
        row: Option<usize>,
        column: Option<usize>,
    },
    /// Notify the host that an overlay (popup, modal, etc.) has opened or closed.
    /// `rect: Some(r)` registers the overlay; `rect: None` deregisters it.
    OverlayChanged {
        id: Id,
        rect: Option<Rect>,
    },
    /// Request that a toast notification be shown.
    ToastRequested {
        id: Id,
        kind: ToastKind,
        message: String,
        /// Override auto-dismiss delay in ms. `Some(0)` = never dismiss. `None` = use theme default.
        duration_ms: Option<u64>,
    },
    /// A navigation menu item was activated (clicked or Enter pressed).
    NavItemSelected {
        id: Id,
        key: String,
        label: String,
    },
}

impl UiAction {
    pub fn source_id(&self) -> &Id {
        match self {
            Self::SystemHitTest { id, .. }
            | Self::AccordionToggled { id, .. }
            | Self::ComponentEvent { id, .. }
            | Self::ColorSelected { id, .. }
            | Self::GlyphSelected { id, .. }
            | Self::TableCellSelected { id, .. }
            | Self::TableCellRightClicked { id, .. }
            | Self::TableCellDoubleClicked { id, .. }
            | Self::RadioChanged { id, .. }
            | Self::ToggleChanged { id, .. }
            | Self::InputChanged { id, .. }
            | Self::InputSubmitted { id, .. }
            | Self::ScrollUp { id, .. }
            | Self::ScrollPageUp { id, .. }
            | Self::ScrollDown { id, .. }
            | Self::ScrollPageDown { id, .. }
            | Self::ScrollLeft { id, .. }
            | Self::ScrollPageLeft { id, .. }
            | Self::ScrollRight { id, .. }
            | Self::ScrollPageRight { id, .. }
            | Self::ScrollDragStart { id, .. }
            | Self::ScrollDragged { id, .. }
            | Self::ScrollDragEnd { id, .. }
            | Self::ListSelectionChanged { id, .. }
            | Self::TableSelectionChanged { id, .. }
            | Self::TableRowToggled { id, .. }
            | Self::TableSorted { id, .. }
            | Self::TableFiltered { id, .. }
            | Self::TreeSelectionChanged { id, .. }
            | Self::TreeNodeToggled { id, .. }
            | Self::TooltipRequested { id, .. }
            | Self::OverlayChanged { id, .. }
            | Self::ToastRequested { id, .. }
            | Self::NavItemSelected { id, .. } => id,
        }
    }
}

/// Implemented by enums that want to be used with [`select_box_enum!`].
/// Return a static slice of every variant in display order.
pub trait Variants: Sized + std::fmt::Display + Into<String> + Clone {
    fn variants() -> &'static [Self];
}
