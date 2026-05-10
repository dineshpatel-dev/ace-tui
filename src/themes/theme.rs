use std::collections::{HashMap, HashSet};

use ratatui::style::{Color, Modifier};

use crate::components::padding::Padding;

pub const THEME_BORDER: &str = "system.border";
pub const THEME_BORDER_FOCUS: &str = "system.border.focus";
pub const THEME_BORDER_RESIZE: &str = "system.border.resize";
pub const THEME_NORMAL: &str = "system.normal";
pub const THEME_PRIMARY: &str = "system.primary";
pub const THEME_PRIMARY_FOCUS: &str = "system.primary.focus";
pub const THEME_SECONDARY: &str = "system.secondary";
pub const THEME_SECONDARY_FOCUS: &str = "system.secondary.focus";
pub const THEME_INFO: &str = "system.info";
pub const THEME_INFO_FOCUS: &str = "system.info.focus";
pub const THEME_WARNING: &str = "system.warning";
pub const THEME_WARNING_FOCUS: &str = "system.warning.focus";
pub const THEME_ERROR: &str = "system.error";
pub const THEME_ERROR_FOCUS: &str = "system.error.focus";
pub const THEME_PANE_BORDER_TYPE: &str = "system.pane.border.type";
pub const THEME_DATAENTRY_BACKGROUND: &str = "system.dataentry.background";
pub const THEME_FOCUS_MODIFIERS: &str = "system.focus.modifiers";
pub const THEME_BORDER_TYPE: &str = "system.border.type";
pub const THEME_BORDER_SHOW: &str = "system.border.show";
pub const THEME_BORDER_KIND: &str = "system.border.kind";
pub const THEME_TOOLTIP: &str = "system.tooltip";
pub const THEME_TOOLTIP_BORDER: &str = "system.tooltip.border";
pub const THEME_TOOLTIP_BORDER_TYPE: &str = "system.tooltip.border.type";
pub const THEME_TOOLTIP_DELAY_MS: &str = "system.tooltip.delay_ms";
pub const THEME_TOOLTIP_PADDING: &str = "system.tooltip.padding";
pub const THEME_SELECT_DROPDOWN_BORDER_KIND: &str = "system.select.dropdown.border.kind";
pub const THEME_SCROLLBAR_COLORS: &str = "system.scrollbar.colors";
pub const THEME_SCROLLBAR_COLORS_FOCUS: &str = "system.scrollbar.colors.focus";
pub const THEME_SCROLLBAR_VERTICAL_ARROW_UP: &str = "system.scrollbar.vertical.arrow.up";
pub const THEME_SCROLLBAR_VERTICAL_ARROW_DOWN: &str = "system.scrollbar.vertical.arrow.down";
pub const THEME_SCROLLBAR_VERTICAL_TRACKER: &str = "system.scrollbar.vertical.tracker";
pub const THEME_SCROLLBAR_VERTICAL_THUMB: &str = "system.scrollbar.vertical.thumb";
pub const THEME_SCROLLBAR_HORIZONTAL_ARROW_LEFT: &str = "system.scrollbar.horizontal.arrow.left";
pub const THEME_SCROLLBAR_HORIZONTAL_ARROW_RIGHT: &str = "system.scrollbar.horizontal.arrow.right";
pub const THEME_SCROLLBAR_HORIZONTAL_TRACKER: &str = "system.scrollbar.horizontal.tracker";
pub const THEME_SCROLLBAR_HORIZONTAL_THUMB: &str = "system.scrollbar.horizontal.thumb";
pub const THEME_SCROLLBAR_CORNER: &str = "system.scrollbar.corner";
pub const THEME_LOADING_GLYPH: &str = "system.loading.glyph";
pub const THEME_PANE_TITLE: &str = "system.pane.title";
pub const THEME_PANE_TITLE_FOCUS: &str = "system.pane.title.focus";
pub const THEME_PANE_TITLEBAR: &str = "system.pane.titlebar";
pub const THEME_PANE_TITLEBAR_FOCUS: &str = "system.pane.titlebar.focus";
pub const THEME_PANE_TITLEBAR_GRADIENT_START: &str = "system.pane.titlebar.gradient.start";
pub const THEME_PANE_TITLEBAR_GRADIENT_END: &str = "system.pane.titlebar.gradient.end";
pub const THEME_PANE_TITLEBAR_FOCUS_GRADIENT_START: &str =
    "system.pane.titlebar.focus.gradient.start";
pub const THEME_PANE_TITLEBAR_FOCUS_GRADIENT_END: &str = "system.pane.titlebar.focus.gradient.end";
pub const THEME_PANE_STATUS: &str = "system.pane.status";
pub const THEME_PANE_STATUS_FOCUS: &str = "system.pane.status.focus";
pub const THEME_PANE_STATUSBAR: &str = "system.pane.statusbar";
pub const THEME_PANE_STATUSBAR_FOCUS: &str = "system.pane.statusbar.focus";
pub const THEME_WINDOW_BORDER_TOP: &str = "system.window.border.top";
pub const THEME_WINDOW_BACKGROUND: &str = "system.window.background";
pub const THEME_WINDOW_BACKGROUND_FOCUS: &str = "system.window.background.focus";
pub const THEME_WINDOW_TITLE: &str = "system.window.title";
pub const THEME_WINDOW_TITLE_FOCUS: &str = "system.window.title.focus";
pub const THEME_WINDOW_TITLEBAR: &str = "system.window.titlebar";
pub const THEME_WINDOW_TITLEBAR_FOCUS: &str = "system.window.titlebar.focus";
/// Colour of the split-bar divider in its resting (unfocused) state.
pub const THEME_SPLIT_BAR: &str = "system.split.bar";
/// Colour of the split-bar divider when the cursor is over it or it is being dragged.
pub const THEME_SPLIT_BAR_HOVER: &str = "system.split.bar.hover";
/// Internal theme flag — set to `Bool(true)` by `SplitPane` on its child context when
/// `show_split_bar` is active so that child components can suppress their own resize
/// corner indicator.
pub const THEME_SPLIT_MANAGED: &str = "system.split.managed";
/// Glyph shown in the filter row of a filterable column when the filter is empty.
pub const THEME_TABLE_FILTER_INACTIVE: &str = "system.table.filter.inactive";
/// Glyph shown in the filter row of a filterable column when the filter has text.
pub const THEME_TABLE_FILTER_ACTIVE: &str = "system.table.filter.active";
/// Glyph shown in a sortable column header when the column has no active sort order.
pub const THEME_TABLE_SORT_NONE: &str = "system.table.sort.none";
/// Glyph shown in a sortable column header when the column is sorted ascending.
pub const THEME_TABLE_SORT_ASC: &str = "system.table.sort.asc";
/// Glyph shown in a sortable column header when the column is sorted descending.
pub const THEME_TABLE_SORT_DESC: &str = "system.table.sort.desc";

/// FgBg style for Info toasts (defaults to THEME_INFO alias).
pub const THEME_TOAST_INFO: &str = "system.toast.info";
/// FgBg style for Success toasts (defaults to THEME_PRIMARY alias).
pub const THEME_TOAST_SUCCESS: &str = "system.toast.success";
/// FgBg style for Warning toasts (defaults to THEME_WARNING alias).
pub const THEME_TOAST_WARNING: &str = "system.toast.warning";
/// FgBg style for Error toasts (defaults to THEME_ERROR alias).
pub const THEME_TOAST_ERROR: &str = "system.toast.error";
/// Glyph used for the close button on each toast.
pub const THEME_TOAST_CLOSE_GLYPH: &str = "system.toast.close.glyph";
/// Width of each toast notification in columns.
pub const THEME_TOAST_WIDTH: &str = "system.toast.width";
/// Default auto-dismiss delay in milliseconds (0 = never auto-dismiss).
pub const THEME_TOAST_DURATION_MS: &str = "system.toast.duration_ms";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FgBg {
    pub fg: Color,
    pub bg: Color,
}

impl FgBg {
    pub const fn new(fg: Color, bg: Color) -> Self {
        Self { fg, bg }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ThemeValue {
    FgBg(FgBg),
    Color(Color),
    Char(char),
    Text(String),
    Bool(bool),
    U16(u16),
    Modifier(Modifier),
    Padding(Padding),
    Alias(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Theme {
    values: HashMap<String, ThemeValue>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ThemeScope {
    prefix: String,
    overrides: HashMap<String, ThemeValue>,
}

impl ThemeScope {
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
            overrides: HashMap::new(),
        }
    }

    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = prefix.into();
        self
    }

    pub fn qualify(&self, suffix: &str) -> String {
        if self.prefix.is_empty() {
            suffix.to_string()
        } else if suffix.is_empty() {
            self.prefix.clone()
        } else {
            format!("{}.{}", self.prefix, suffix)
        }
    }

    pub fn set(&mut self, suffix: impl Into<String>, value: ThemeValue) {
        self.overrides.insert(self.qualify(&suffix.into()), value);
    }

    pub fn set_attr(&mut self, state: &str, item: &str, value: ThemeValue) {
        self.set(format!("{state}.{item}"), value);
    }

    pub fn set_style(&mut self, state: &str, style: ratatui::style::Style) {
        if let Some(fg) = style.fg {
            self.set_attr(state, "fg", ThemeValue::Color(fg));
        }
        if let Some(bg) = style.bg {
            self.set_attr(state, "bg", ThemeValue::Color(bg));
        }
        if !style.add_modifier.is_empty() {
            self.set_attr(state, "modifier", ThemeValue::Modifier(style.add_modifier));
        }
    }

    pub fn has(&self, suffix: &str) -> bool {
        self.overrides.contains_key(&self.qualify(suffix))
    }

    pub fn clear(&mut self, suffix: &str) {
        self.overrides.remove(&self.qualify(suffix));
    }

    fn resolve_scoped_value_inner(
        &self,
        theme: &Theme,
        key: &str,
        seen: &mut HashSet<String>,
    ) -> Option<ThemeValue> {
        if !seen.insert(key.to_string()) {
            return None;
        }
        let value = self
            .overrides
            .get(key)
            .cloned()
            .or_else(|| theme.values.get(key).cloned())?;
        match value {
            ThemeValue::Alias(next) => {
                let next_key = if next.contains('.') {
                    next
                } else {
                    self.qualify(&next)
                };
                self.resolve_scoped_value_inner(theme, &next_key, seen)
            }
            value => Some(value),
        }
    }

    pub fn resolve_value(&self, theme: &Theme, suffix: &str) -> Option<ThemeValue> {
        let mut seen = HashSet::new();
        self.resolve_scoped_value_inner(theme, &self.qualify(suffix), &mut seen)
    }

    pub fn resolve_text(&self, theme: &Theme, suffix: &str) -> Option<String> {
        match self.resolve_value(theme, suffix)? {
            ThemeValue::Text(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_color(&self, theme: &Theme, suffix: &str) -> Option<Color> {
        match self.resolve_value(theme, suffix)? {
            ThemeValue::Color(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_modifier(&self, theme: &Theme, suffix: &str) -> Option<Modifier> {
        match self.resolve_value(theme, suffix)? {
            ThemeValue::Modifier(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_padding(&self, theme: &Theme, suffix: &str) -> Option<Padding> {
        match self.resolve_value(theme, suffix)? {
            ThemeValue::Padding(value) => Some(value),
            _ => None,
        }
    }

    pub fn text_or(&self, theme: &Theme, suffix: &str, fallback: impl Into<String>) -> String {
        self.resolve_text(theme, suffix)
            .unwrap_or_else(|| fallback.into())
    }

    pub fn color_or(&self, theme: &Theme, suffix: &str, fallback: Color) -> Color {
        self.resolve_color(theme, suffix).unwrap_or(fallback)
    }

    pub fn modifier_or(&self, theme: &Theme, suffix: &str, fallback: Modifier) -> Modifier {
        self.resolve_modifier(theme, suffix).unwrap_or(fallback)
    }

    pub fn padding_or(&self, theme: &Theme, suffix: &str, fallback: Padding) -> Padding {
        self.resolve_padding(theme, suffix).unwrap_or(fallback)
    }

    pub fn style_or(
        &self,
        theme: &Theme,
        state: &str,
        fallback: ratatui::style::Style,
    ) -> ratatui::style::Style {
        let mut style = fallback;
        if let Some(fg) = self.resolve_color(theme, &format!("{state}.fg")) {
            style = style.fg(fg);
        }
        if let Some(bg) = self.resolve_color(theme, &format!("{state}.bg")) {
            style = style.bg(bg);
        }
        if let Some(modifier) = self.resolve_modifier(theme, &format!("{state}.modifier")) {
            style = style.add_modifier(modifier);
        }
        style
    }
}

impl Theme {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn deep_clone(&self) -> Self {
        self.clone()
    }

    pub fn set(&mut self, key: impl Into<String>, value: ThemeValue) {
        self.values.insert(key.into(), value);
    }

    pub fn with(mut self, key: impl Into<String>, value: ThemeValue) -> Self {
        self.set(key, value);
        self
    }

    pub fn set_alias(&mut self, key: impl Into<String>, target: impl Into<String>) {
        self.values
            .insert(key.into(), ThemeValue::Alias(target.into()));
    }

    pub fn with_alias(mut self, key: impl Into<String>, target: impl Into<String>) -> Self {
        self.set_alias(key, target);
        self
    }

    pub fn merge_from(&mut self, overrides: &Theme) {
        for (key, value) in &overrides.values {
            self.values.insert(key.clone(), value.clone());
        }
    }

    pub fn merged_with(mut self, overrides: &Theme) -> Self {
        self.merge_from(overrides);
        self
    }

    pub fn resolve_value(&self, key: &str) -> Option<ThemeValue> {
        let mut current = key.to_string();
        let mut seen = HashSet::new();
        loop {
            if !seen.insert(current.clone()) {
                return None;
            }
            match self.values.get(&current)?.clone() {
                ThemeValue::Alias(next) => current = next,
                value => return Some(value),
            }
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &ThemeValue)> {
        self.values.iter().map(|(key, value)| (key.as_str(), value))
    }

    pub fn resolve_fgbg(&self, key: &str) -> Option<FgBg> {
        match self.resolve_value(key)? {
            ThemeValue::FgBg(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_color(&self, key: &str) -> Option<Color> {
        match self.resolve_value(key)? {
            ThemeValue::Color(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_modifier(&self, key: &str) -> Option<Modifier> {
        match self.resolve_value(key)? {
            ThemeValue::Modifier(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_padding(&self, key: &str) -> Option<Padding> {
        match self.resolve_value(key)? {
            ThemeValue::Padding(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_char(&self, key: &str) -> Option<char> {
        match self.resolve_value(key)? {
            ThemeValue::Char(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_text(&self, key: &str) -> Option<String> {
        match self.resolve_value(key)? {
            ThemeValue::Text(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_bool(&self, key: &str) -> Option<bool> {
        match self.resolve_value(key)? {
            ThemeValue::Bool(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_u16(&self, key: &str) -> Option<u16> {
        match self.resolve_value(key)? {
            ThemeValue::U16(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_value_from_keys(&self, keys: &[&str]) -> Option<ThemeValue> {
        keys.iter().find_map(|key| self.resolve_value(key))
    }

    pub fn resolve_fgbg_from_keys(&self, keys: &[&str]) -> Option<FgBg> {
        match self.resolve_value_from_keys(keys)? {
            ThemeValue::FgBg(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_color_from_keys(&self, keys: &[&str]) -> Option<Color> {
        match self.resolve_value_from_keys(keys)? {
            ThemeValue::Color(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_modifier_from_keys(&self, keys: &[&str]) -> Option<Modifier> {
        match self.resolve_value_from_keys(keys)? {
            ThemeValue::Modifier(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_padding_from_keys(&self, keys: &[&str]) -> Option<Padding> {
        match self.resolve_value_from_keys(keys)? {
            ThemeValue::Padding(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_char_from_keys(&self, keys: &[&str]) -> Option<char> {
        match self.resolve_value_from_keys(keys)? {
            ThemeValue::Char(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_text_from_keys(&self, keys: &[&str]) -> Option<String> {
        match self.resolve_value_from_keys(keys)? {
            ThemeValue::Text(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_bool_from_keys(&self, keys: &[&str]) -> Option<bool> {
        match self.resolve_value_from_keys(keys)? {
            ThemeValue::Bool(value) => Some(value),
            _ => None,
        }
    }

    pub fn resolve_u16_from_keys(&self, keys: &[&str]) -> Option<u16> {
        match self.resolve_value_from_keys(keys)? {
            ThemeValue::U16(value) => Some(value),
            _ => None,
        }
    }

    pub fn fgbg_or_default(&self, key: &str) -> FgBg {
        self.resolve_fgbg(key)
            .or_else(|| Theme::default().resolve_fgbg(key))
            .unwrap_or(FgBg::new(Color::White, Color::Black))
    }

    pub fn modifier_or_default(&self, key: &str) -> Modifier {
        self.resolve_modifier(key)
            .or_else(|| Theme::default().resolve_modifier(key))
            .unwrap_or(Modifier::empty())
    }

    pub fn padding_or_default(&self, key: &str) -> Padding {
        self.resolve_padding(key)
            .or_else(|| Theme::default().resolve_padding(key))
            .unwrap_or_default()
    }

    pub fn char_or_default(&self, key: &str, fallback: char) -> char {
        self.resolve_char(key)
            .or_else(|| Theme::default().resolve_char(key))
            .unwrap_or(fallback)
    }

    pub fn color_or_default(&self, key: &str, fallback: Color) -> Color {
        self.resolve_color(key)
            .or_else(|| Theme::default().resolve_color(key))
            .unwrap_or(fallback)
    }

    pub fn text_or_default(&self, key: &str, fallback: impl Into<String>) -> String {
        self.resolve_text(key)
            .or_else(|| Theme::default().resolve_text(key))
            .unwrap_or_else(|| fallback.into())
    }

    pub fn bool_or_default(&self, key: &str, fallback: bool) -> bool {
        self.resolve_bool(key)
            .or_else(|| Theme::default().resolve_bool(key))
            .unwrap_or(fallback)
    }

    pub fn u16_or_default(&self, key: &str, fallback: u16) -> u16 {
        self.resolve_u16(key)
            .or_else(|| Theme::default().resolve_u16(key))
            .unwrap_or(fallback)
    }

    pub fn fgbg_from_keys_or_default(&self, keys: &[&str], fallback: FgBg) -> FgBg {
        self.resolve_fgbg_from_keys(keys)
            .or_else(|| Theme::default().resolve_fgbg_from_keys(keys))
            .unwrap_or(fallback)
    }

    pub fn modifier_from_keys_or_default(&self, keys: &[&str], fallback: Modifier) -> Modifier {
        self.resolve_modifier_from_keys(keys)
            .or_else(|| Theme::default().resolve_modifier_from_keys(keys))
            .unwrap_or(fallback)
    }

    pub fn padding_from_keys_or_default(&self, keys: &[&str], fallback: Padding) -> Padding {
        self.resolve_padding_from_keys(keys)
            .or_else(|| Theme::default().resolve_padding_from_keys(keys))
            .unwrap_or(fallback)
    }

    pub fn char_from_keys_or_default(&self, keys: &[&str], fallback: char) -> char {
        self.resolve_char_from_keys(keys)
            .or_else(|| Theme::default().resolve_char_from_keys(keys))
            .unwrap_or(fallback)
    }

    pub fn text_from_keys_or_default(&self, keys: &[&str], fallback: impl Into<String>) -> String {
        self.resolve_text_from_keys(keys)
            .or_else(|| Theme::default().resolve_text_from_keys(keys))
            .unwrap_or_else(|| fallback.into())
    }

    pub fn bool_from_keys_or_default(&self, keys: &[&str], fallback: bool) -> bool {
        self.resolve_bool_from_keys(keys)
            .or_else(|| Theme::default().resolve_bool_from_keys(keys))
            .unwrap_or(fallback)
    }

    pub fn u16_from_keys_or_default(&self, keys: &[&str], fallback: u16) -> u16 {
        self.resolve_u16_from_keys(keys)
            .or_else(|| Theme::default().resolve_u16_from_keys(keys))
            .unwrap_or(fallback)
    }

    pub fn color_from_keys_or_default(&self, keys: &[&str], fallback: Color) -> Color {
        self.resolve_color_from_keys(keys)
            .or_else(|| Theme::default().resolve_color_from_keys(keys))
            .unwrap_or(fallback)
    }
}

impl Default for Theme {
    fn default() -> Self {
        let mut theme = Self {
            values: HashMap::new(),
        };

        theme.set(
            THEME_BORDER,
            ThemeValue::FgBg(FgBg::new(Color::Gray, Color::Black)),
        );
        theme.set(
            THEME_BORDER_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Black)),
        );
        theme.set(
            THEME_BORDER_RESIZE,
            ThemeValue::FgBg(FgBg::new(Color::Cyan, Color::Black)),
        );
        theme.set(
            THEME_WINDOW_BACKGROUND,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Rgb(14, 14, 14))),
        );
        theme.set(
            THEME_WINDOW_BACKGROUND_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Rgb(20, 20, 20))),
        );
        theme.set_alias(THEME_PANE_TITLE, THEME_NORMAL);
        theme.set(
            THEME_PANE_TITLE_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Rgb(58, 58, 58))),
        );
        theme.set(
            THEME_PANE_TITLEBAR,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Rgb(48, 48, 48))),
        );
        theme.set(
            THEME_PANE_TITLEBAR_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Rgb(70, 70, 70))),
        );
        theme.set(
            THEME_PANE_TITLEBAR_GRADIENT_START,
            ThemeValue::Color(Color::Rgb(48, 48, 48)),
        );
        theme.set(
            THEME_PANE_TITLEBAR_GRADIENT_END,
            ThemeValue::Color(Color::Black),
        );
        theme.set(
            THEME_PANE_TITLEBAR_FOCUS_GRADIENT_START,
            ThemeValue::Color(Color::Rgb(103, 18, 105)),
        );
        theme.set(
            THEME_PANE_TITLEBAR_FOCUS_GRADIENT_END,
            ThemeValue::Color(Color::Rgb(45, 45, 45)),
        );
        theme.set_alias(THEME_PANE_STATUS, THEME_PANE_TITLE);
        theme.set_alias(THEME_PANE_STATUS_FOCUS, THEME_PANE_TITLE_FOCUS);
        theme.set_alias(THEME_PANE_STATUSBAR, THEME_PANE_TITLEBAR);
        theme.set_alias(THEME_PANE_STATUSBAR_FOCUS, THEME_PANE_TITLEBAR_FOCUS);
        theme.set_alias(THEME_WINDOW_TITLE, THEME_PANE_TITLE);
        theme.set(
            THEME_WINDOW_TITLE_FOCUS,
            ThemeValue::Alias(THEME_PANE_TITLE_FOCUS.to_string()),
        );
        theme.set(
            THEME_WINDOW_TITLEBAR,
            ThemeValue::Alias(THEME_PANE_TITLEBAR.to_string()),
        );
        theme.set(
            THEME_WINDOW_TITLEBAR_FOCUS,
            ThemeValue::Alias(THEME_PANE_TITLEBAR_FOCUS.to_string()),
        );
        theme.set(
            THEME_SPLIT_BAR,
            ThemeValue::FgBg(FgBg::new(Color::Rgb(50, 50, 50), Color::Reset)),
        );
        theme.set(
            THEME_SPLIT_BAR_HOVER,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Reset)),
        );
        theme.set(
            THEME_NORMAL,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Black)),
        );
        theme.set(
            THEME_TOOLTIP,
            ThemeValue::FgBg(FgBg::new(Color::Black, Color::Rgb(255, 255, 210))),
        );
        theme.set(
            THEME_TOOLTIP_BORDER,
            ThemeValue::FgBg(FgBg::new(
                Color::Rgb(160, 140, 80),
                Color::Rgb(255, 255, 210),
            )),
        );
        theme.set(
            THEME_TOOLTIP_BORDER_TYPE,
            ThemeValue::Text("rounded".to_string()),
        );
        theme.set(THEME_TOOLTIP_DELAY_MS, ThemeValue::U16(3000));
        theme.set(
            THEME_TOOLTIP_PADDING,
            ThemeValue::Padding(Padding::horizontal_padding_1()),
        );
        theme.set(
            THEME_TABLE_SORT_NONE,
            ThemeValue::Text("\u{2195}".to_string()),
        );
        theme.set(
            THEME_TABLE_SORT_ASC,
            ThemeValue::Text("\u{2191}".to_string()),
        );
        theme.set(
            THEME_TABLE_SORT_DESC,
            ThemeValue::Text("\u{2193}".to_string()),
        );
        theme.set(
            THEME_TABLE_FILTER_INACTIVE,
            ThemeValue::Text("\u{2262}".to_string()),
        );
        theme.set(
            THEME_TABLE_FILTER_ACTIVE,
            ThemeValue::Text("\u{2261}".to_string()),
        );
        theme.set(
            THEME_PRIMARY,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Green)),
        );
        theme.set(
            THEME_PRIMARY_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::Black, Color::LightGreen)),
        );
        theme.set(
            THEME_SECONDARY,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Blue)),
        );
        theme.set(
            THEME_SECONDARY_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::Yellow, Color::Blue)),
        );
        theme.set(
            THEME_INFO,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Cyan)),
        );
        theme.set(
            THEME_INFO_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::Black, Color::LightCyan)),
        );
        theme.set(
            THEME_WARNING,
            ThemeValue::FgBg(FgBg::new(Color::Black, Color::Yellow)),
        );
        theme.set(
            THEME_WARNING_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::Black, Color::LightYellow)),
        );
        theme.set(
            THEME_ERROR,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::Red)),
        );
        theme.set(
            THEME_ERROR_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::White, Color::LightRed)),
        );

        theme.set_alias("system.button.default", THEME_SECONDARY);
        theme.set_alias("system.button.focus", THEME_SECONDARY_FOCUS);
        theme.set_alias("system.button.success", THEME_PRIMARY);
        theme.set_alias("system.button.success.focus", THEME_PRIMARY_FOCUS);
        theme.set_alias("system.button.secondary", THEME_SECONDARY);
        theme.set_alias("system.button.secondary.focus", THEME_SECONDARY_FOCUS);
        theme.set_alias("system.button.danger", THEME_ERROR);
        theme.set_alias("system.button.danger.focus", THEME_ERROR_FOCUS);
        theme.set_alias("system.button.info", THEME_INFO);
        theme.set_alias("system.button.info.focus", THEME_INFO_FOCUS);
        theme.set_alias("system.button.warning", THEME_WARNING);
        theme.set_alias("system.button.warning.focus", THEME_WARNING_FOCUS);
        theme.set(
            "system.button.disabled",
            ThemeValue::FgBg(FgBg::new(Color::DarkGray, Color::Rgb(32, 32, 32))),
        );
        theme.set_alias("system.button.disabled.focus", "system.button.disabled");

        theme.set(
            "system.button.default.padding",
            ThemeValue::Padding(Padding::horizontal_padding_1()),
        );
        theme.set(
            "system.button.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.input.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.label.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.checkbox.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.radio.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.toggle.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.select.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.list.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.tree.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.table.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.line.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.progress.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.chip.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.colorgrid.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.scrollview.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.menu.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            "system.accordion.border.type",
            ThemeValue::Text("none".to_string()),
        );
        theme.set(
            THEME_DATAENTRY_BACKGROUND,
            ThemeValue::Color(Color::Rgb(32, 32, 32)),
        );
        theme.set_alias("system.input.default.bg", THEME_DATAENTRY_BACKGROUND);
        theme.set(
            "system.input.focus.bg",
            ThemeValue::Color(Color::Rgb(32, 32, 32)),
        );
        theme.set_alias("system.input.default.fg", THEME_NORMAL);
        theme.set_alias("system.input.focus.fg", THEME_NORMAL);
        theme.set_alias("system.select.default.bg", THEME_DATAENTRY_BACKGROUND);
        theme.set(
            "system.accordion.default.fg",
            ThemeValue::Color(
                theme
                    .resolve_fgbg(THEME_PANE_TITLE)
                    .unwrap_or(FgBg::new(Color::White, Color::Black))
                    .fg,
            ),
        );
        theme.set(
            "system.accordion.focus.fg",
            ThemeValue::Color(
                theme
                    .resolve_fgbg(THEME_PANE_TITLE_FOCUS)
                    .unwrap_or(FgBg::new(Color::White, Color::Black))
                    .fg,
            ),
        );
        theme.set(
            "system.accordion.default.bg",
            ThemeValue::Color(
                theme
                    .resolve_fgbg(THEME_PANE_TITLEBAR)
                    .unwrap_or(FgBg::new(Color::White, Color::Black))
                    .bg,
            ),
        );
        theme.set(
            "system.accordion.focus.bg",
            ThemeValue::Color(
                theme
                    .resolve_fgbg(THEME_PANE_TITLEBAR_FOCUS)
                    .unwrap_or(FgBg::new(Color::White, Color::Black))
                    .bg,
            ),
        );
        theme.set_alias(
            "system.accordion.highlighted.fg",
            "system.accordion.focus.fg",
        );
        theme.set_alias(
            "system.accordion.highlighted.bg",
            "system.accordion.focus.bg",
        );
        theme.set(
            "system.accordion.icon.open.glyph",
            ThemeValue::Text("\u{25BE}".to_string()),
        );
        theme.set(
            "system.accordion.icon.closed.glyph",
            ThemeValue::Text("\u{25B8}".to_string()),
        );
        theme.set_alias(
            "system.accordion.icon.default.fg",
            "system.accordion.default.fg",
        );
        theme.set_alias(
            "system.accordion.icon.default.bg",
            "system.accordion.default.bg",
        );
        theme.set_alias(
            "system.accordion.icon.focus.fg",
            "system.accordion.focus.fg",
        );
        theme.set_alias(
            "system.accordion.icon.focus.bg",
            "system.accordion.focus.bg",
        );
        theme.set_alias(
            "system.accordion.icon.highlighted.fg",
            "system.accordion.focus.fg",
        );
        theme.set_alias(
            "system.accordion.icon.highlighted.bg",
            "system.accordion.focus.bg",
        );
        theme.set(
            "system.toggle.on.glyph",
            ThemeValue::Text("   \u{25CF}".to_string()),
        );
        theme.set(
            "system.toggle.default.glyph",
            ThemeValue::Text("\u{25CF}   ".to_string()),
        );
        theme.set_alias("system.toggle.on", THEME_PRIMARY);
        theme.set_alias("system.toggle.default", THEME_SECONDARY);
        theme.set_alias("system.toggle.on.focus", THEME_PRIMARY_FOCUS);
        theme.set_alias("system.toggle.focus", THEME_SECONDARY_FOCUS);
        theme.set_alias("system.toggle.on.highlighted", THEME_PRIMARY_FOCUS);
        theme.set_alias("system.toggle.highlighted", THEME_SECONDARY_FOCUS);
        theme.set_alias("system.toggle.on.disabled", "system.button.disabled");
        theme.set_alias("system.toggle.disabled", "system.button.disabled");
        theme.set(
            "system.select.default.glyph",
            ThemeValue::Text("\u{25BC}".to_string()),
        );
        let input_fg = theme
            .resolve_color("system.input.default.fg")
            .unwrap_or(Color::White);
        let input_bg = theme
            .resolve_color("system.input.default.bg")
            .unwrap_or(Color::Black);
        let input_fg_focus = theme
            .resolve_color("system.input.focus.fg")
            .unwrap_or(Color::White);
        let input_bg_focus = theme
            .resolve_color("system.input.focus.bg")
            .unwrap_or(Color::Black);
        theme.set(
            "system.select.default",
            ThemeValue::FgBg(FgBg::new(input_fg, input_bg)),
        );
        theme.set(
            "system.select.focus",
            ThemeValue::FgBg(FgBg::new(input_fg_focus, input_bg_focus)),
        );
        theme.set_alias("system.menu.default", "system.select.default");
        theme.set_alias("system.menu.focus", "system.select.focus");
        theme.set_alias("system.menu.highlighted", "system.select.focus");
        theme.set_alias("system.menu.dropdown.default", "system.menu.default");
        theme.set_alias("system.menu.item.default", THEME_NORMAL);
        theme.set(
            "system.menu.item.default.bg",
            ThemeValue::Color(Color::Rgb(22, 22, 38)),
        );
        theme.set_alias("system.menu.item.highlighted", THEME_PRIMARY);
        theme.set_alias("system.menu.item.disabled", "system.button.disabled");
        theme.set_alias("system.menu.item.separator", THEME_BORDER);
        theme.set(
            "system.menu.item.submenu.glyph",
            ThemeValue::Text("\u{25B8}".to_string()),
        );
        theme.set(
            "system.menu.item.checkbox.checked.glyph",
            ThemeValue::Text("\u{2611}".to_string()),
        );
        theme.set(
            "system.menu.item.checkbox.unchecked.glyph",
            ThemeValue::Text("\u{2610}".to_string()),
        );
        theme.set(
            "system.menu.item.radio.selected.glyph",
            ThemeValue::Text("\u{25C9}".to_string()),
        );
        theme.set(
            "system.menu.item.radio.unselected.glyph",
            ThemeValue::Text("\u{25EF}".to_string()),
        );
        theme.set(
            "system.menu.icon.open.glyph",
            ThemeValue::Text("\u{25BE}".to_string()),
        );
        theme.set(
            "system.menu.icon.closed.glyph",
            ThemeValue::Text("\u{25B8}".to_string()),
        );
        theme.set_alias("system.menu.icon.default", "system.menu.default");
        theme.set_alias("system.menu.icon.focus", "system.menu.focus");
        theme.set_alias("system.menu.icon.highlighted", "system.menu.highlighted");
        theme.set_alias("system.menu.border.default", THEME_BORDER);
        theme.set(
            "system.menu.dropdown.border.default.fg",
            ThemeValue::Color(Color::Rgb(100, 100, 160)),
        );
        theme.set(
            "system.menu.dropdown.border.default.bg",
            ThemeValue::Color(Color::Rgb(22, 22, 38)),
        );
        theme.set(
            "system.menu.dropdown.border.type",
            ThemeValue::Text("rounded".to_string()),
        );
        theme.set("system.menu.submenu.dismiss.delay_ms", ThemeValue::U16(180));
        theme.set(
            "system.select.default.show_unfocused",
            ThemeValue::Bool(true),
        );
        theme.set(
            "system.checkbox.glyph.selected.glyph",
            ThemeValue::Text("\u{2714} ".to_string()),
        );
        theme.set(
            "system.checkbox.glyph.default.glyph",
            ThemeValue::Text("[]".to_string()),
        );
        theme.set(
            "system.checkbox.glyph.default.fg",
            ThemeValue::Color(Color::Gray),
        );
        theme.set(
            "system.checkbox.glyph.default.bg",
            ThemeValue::Color(Color::Rgb(32, 32, 32)),
        );
        theme.set_alias(
            "system.checkbox.glyph.selected.fg",
            "system.checkbox.glyph.default.fg",
        );
        theme.set_alias(
            "system.checkbox.glyph.selected.bg",
            "system.checkbox.glyph.default.bg",
        );
        theme.set(
            "system.radio.glyph.selected.glyph",
            ThemeValue::Text("\u{26AA}".to_string()),
        );
        theme.set(
            "system.radio.glyph.default.glyph",
            ThemeValue::Text("\u{26AB}".to_string()),
        );
        theme.set_alias("system.radio.glyph.selected", THEME_PRIMARY);
        theme.set_alias("system.radio.glyph.default", THEME_SECONDARY);
        theme.set_alias("system.radio.glyph.selected.focus", THEME_PRIMARY_FOCUS);
        theme.set_alias("system.radio.glyph.focus", THEME_SECONDARY_FOCUS);
        theme.set_alias(
            "system.radio.glyph.selected.disabled",
            "system.button.disabled",
        );
        theme.set_alias("system.radio.glyph.disabled", "system.button.disabled");
        theme.set_alias("system.tree.selected", THEME_PRIMARY);
        theme.set_alias("system.tree.highlighted", THEME_SECONDARY);
        theme.set_alias("system.tree.guide", THEME_BORDER);
        theme.set_alias("system.tree.toggle", THEME_PRIMARY);
        theme.set_alias("system.table.selected", THEME_PRIMARY);
        theme.set_alias("system.table.highlighted", THEME_SECONDARY);
        theme.set(
            "system.tree.vertical.glyph",
            ThemeValue::Text("\u{2502}".to_string()),
        );
        theme.set(
            "system.tree.branch.glyph",
            ThemeValue::Text("\u{251C}\u{2500}".to_string()),
        );
        theme.set(
            "system.tree.last_branch.glyph",
            ThemeValue::Text("\u{2514}\u{2500}".to_string()),
        );
        theme.set(
            "system.tree.expanded.glyph",
            ThemeValue::Text("\u{25BE}".to_string()),
        );
        theme.set(
            "system.tree.collapsed.glyph",
            ThemeValue::Text("\u{25B8}".to_string()),
        );
        theme.set(
            "system.select.dropdown.border.type",
            ThemeValue::Text("rounded".to_string()),
        );
        theme.set(
            THEME_FOCUS_MODIFIERS,
            ThemeValue::Modifier(Modifier::UNDERLINED),
        );
        theme.set(THEME_BORDER_TYPE, ThemeValue::Text("rounded".to_string()));
        theme.set(THEME_PANE_BORDER_TYPE, ThemeValue::Text("none".to_string()));
        theme.set(
            THEME_SCROLLBAR_VERTICAL_TRACKER,
            ThemeValue::Text("\u{2591}".to_string()),
        );
        theme.set(
            THEME_SCROLLBAR_COLORS,
            ThemeValue::FgBg(FgBg::new(Color::Rgb(88, 88, 88), Color::Reset)),
        );
        theme.set(
            THEME_SCROLLBAR_COLORS_FOCUS,
            ThemeValue::FgBg(FgBg::new(Color::Rgb(180, 180, 180), Color::Reset)),
        );
        theme.set(
            THEME_SCROLLBAR_VERTICAL_ARROW_UP,
            ThemeValue::Text("\u{25B2}".to_string()),
        );
        theme.set(
            THEME_SCROLLBAR_VERTICAL_ARROW_DOWN,
            ThemeValue::Text("\u{25BC}".to_string()),
        );
        theme.set(
            THEME_SCROLLBAR_VERTICAL_THUMB,
            ThemeValue::Text("\u{2588}".to_string()),
        );
        theme.set(
            THEME_SCROLLBAR_HORIZONTAL_ARROW_LEFT,
            ThemeValue::Text("\u{25C4}".to_string()),
        );
        theme.set(
            THEME_SCROLLBAR_HORIZONTAL_ARROW_RIGHT,
            ThemeValue::Text("\u{25BA}".to_string()),
        );
        theme.set(
            THEME_SCROLLBAR_HORIZONTAL_TRACKER,
            ThemeValue::Text("\u{2591}".to_string()),
        );
        theme.set(
            THEME_SCROLLBAR_HORIZONTAL_THUMB,
            ThemeValue::Text("\u{2588}".to_string()),
        );
        theme.set(
            THEME_SCROLLBAR_CORNER,
            ThemeValue::Text("\u{2518}".to_string()),
        );
        theme.set(
            THEME_LOADING_GLYPH,
            ThemeValue::Text("\u{23F3}".to_string()),
        );
        theme.set(THEME_WINDOW_BORDER_TOP, ThemeValue::Char('-'));

        theme.set_alias(THEME_TOAST_INFO, THEME_INFO);
        theme.set_alias(THEME_TOAST_SUCCESS, THEME_PRIMARY);
        theme.set_alias(THEME_TOAST_WARNING, THEME_WARNING);
        theme.set_alias(THEME_TOAST_ERROR, THEME_ERROR);
        theme.set(THEME_TOAST_CLOSE_GLYPH, ThemeValue::Text("x".to_string()));
        theme.set(THEME_TOAST_WIDTH, ThemeValue::U16(42));
        theme.set(THEME_TOAST_DURATION_MS, ThemeValue::U16(5000));

        theme
    }
}
