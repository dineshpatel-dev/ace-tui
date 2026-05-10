use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use std::hash::Hash;

use crate::system::{EventBus, Id as CoreId};
use crate::text::screen_width;
use crate::themes::{THEME_BORDER, THEME_BORDER_FOCUS, THEME_NORMAL, THEME_PRIMARY, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeHint, ThemeBinding, Themed, UiAction, UiActionPayload, UiComponentEvent,
    UiComponentType, UiRawEvent,
};

// ---------------------------------------------------------------------------
// Flat style palette — dark indigo header, distinct from Line's green blocks.
// ---------------------------------------------------------------------------
const FLAT_BAND_BG: Color = Color::Rgb(28, 20, 55);
const FLAT_ACTIVE_BG: Color = Color::Rgb(82, 58, 162);
const FLAT_ACTIVE_FG: Color = Color::White;
const FLAT_INACTIVE_FG: Color = Color::Rgb(170, 155, 215);
const FLAT_HOVER_BG: Color = Color::Rgb(50, 36, 96);
const FLAT_CLOSE_FG: Color = Color::Rgb(130, 115, 175);
const FLAT_SEP_FG: Color = Color::Rgb(55, 40, 100);

// ---------------------------------------------------------------------------
// Raised style palette — normal bg throughout; separator gap is the indicator.
// ---------------------------------------------------------------------------
const RAISED_ACTIVE_FG: Color = Color::White;
const RAISED_INACTIVE_FG: Color = Color::Rgb(100, 105, 135);
const RAISED_HOVER_FG: Color = Color::Rgb(185, 190, 220);
const RAISED_CLOSE_FG: Color = Color::Rgb(100, 105, 135);

// ---------------------------------------------------------------------------
// Underline style palette — transparent bg; accent underline marks active tab.
// ---------------------------------------------------------------------------
const UL_ACTIVE_FG: Color = Color::White;
const UL_INACTIVE_FG: Color = Color::Rgb(90, 95, 120);
const UL_HOVER_FG: Color = Color::Rgb(200, 205, 230);
const UL_ACCENT: Color = Color::Rgb(80, 160, 255);
const UL_DIM_LINE: Color = Color::Rgb(40, 45, 70);
const UL_CLOSE_FG: Color = Color::Rgb(90, 95, 120);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TabBandStyle {
    #[default]
    Line,
    /// Dark-indigo header band; bright-purple active block.
    Flat,
    /// Normal bg throughout; open-bottom separator gap marks the active tab.
    Raised,
    /// Transparent bg; padded tab text; full-width accent line under active tab.
    Underline,
}

#[derive(Clone, Debug)]
pub struct TabEntry {
    pub id: CoreId,
    pub name: String,
    pub closable: bool,
}

impl TabEntry {
    fn label_width(&self) -> u16 {
        let base = screen_width(&self.name).min(u16::MAX as usize) as u16 + 2; // " name "
        if self.closable { base + 2 } else { base } // " name ×" extra " ×"
    }
}

pub struct TabBand<Id = CoreId> {
    pub id: Id,
    pub tabs: Vec<TabEntry>,
    pub active_index: usize,
    pub scroll_offset: usize,
    pub style: TabBandStyle,
    pub show_separator: bool,
    pub focused: bool,
    /// Set by the parent TabbedPane to propagate outer-pane focus for colour purposes.
    pub outer_focused: bool,
    pub centered: bool,
    hovered_index: Option<usize>,
    hovered_close: Option<usize>,
    hovered_right: bool,
    hovered_left: bool,
    theme_binding: ThemeBinding,
}

impl<Id: Clone + Eq + Hash + 'static> TabBand<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            tabs: Vec::new(),
            active_index: 0,
            scroll_offset: 0,
            style: TabBandStyle::default(),
            show_separator: true,
            focused: false,
            outer_focused: false,
            centered: false,
            hovered_index: None,
            hovered_close: None,
            hovered_right: false,
            hovered_left: false,
            theme_binding: ThemeBinding::default(),
        }
    }

    pub fn with_centered(mut self, centered: bool) -> Self {
        self.centered = centered;
        self
    }

    pub fn with_style(mut self, style: TabBandStyle) -> Self {
        self.style = style;
        self
    }

    pub fn with_separator(mut self, show: bool) -> Self {
        self.show_separator = show;
        self
    }

    pub fn add_tab(&mut self, id: CoreId, name: impl Into<String>, closable: bool) {
        self.tabs.push(TabEntry {
            id,
            name: name.into(),
            closable,
        });
    }

    pub fn remove_tab(&mut self, id: &CoreId) {
        let Some(pos) = self.tabs.iter().position(|t| &t.id == id) else {
            return;
        };
        self.tabs.remove(pos);
        if self.active_index >= self.tabs.len() && !self.tabs.is_empty() {
            self.active_index = self.tabs.len() - 1;
        }
        if self.scroll_offset > 0 && self.scroll_offset >= self.tabs.len() {
            self.scroll_offset = self.tabs.len().saturating_sub(1);
        }
    }

    pub fn set_active_by_id(&mut self, id: &CoreId) {
        if let Some(pos) = self.tabs.iter().position(|t| &t.id == id) {
            self.active_index = pos;
            self.ensure_active_visible(80);
        }
    }

    pub fn active_tab_id(&self) -> Option<&CoreId> {
        self.tabs.get(self.active_index).map(|t| &t.id)
    }

    pub fn band_height(&self) -> u16 {
        1 + if self.show_separator { 1 } else { 0 }
    }

    fn border_fg(&self, theme: &Theme) -> Color {
        if self.focused || self.outer_focused {
            theme.fgbg_or_default(THEME_BORDER_FOCUS).fg
        } else {
            theme.fgbg_or_default(THEME_BORDER).fg
        }
    }

    fn ensure_active_visible(&mut self, width: u16) {
        if self.active_index < self.scroll_offset {
            self.scroll_offset = self.active_index;
            return;
        }
        let left_arrow_w: u16 = if self.scroll_offset > 0 { 2 } else { 0 };
        let right_arrow_w: u16 = 2;
        let usable = width.saturating_sub(left_arrow_w + right_arrow_w);
        let mut used = 0u16;
        for (i, tab) in self.tabs.iter().enumerate().skip(self.scroll_offset) {
            if i == self.active_index {
                return;
            }
            used = used.saturating_add(tab.label_width());
            if used >= usable {
                self.scroll_offset += 1;
                self.ensure_active_visible(width);
                return;
            }
        }
    }

    fn compute_layout(&self, area: Rect) -> TabLayout {
        let show_left = self.scroll_offset > 0;
        let mut x = area.x;
        if show_left {
            x += 2;
        }
        if self.centered && !show_left {
            let total_w: u16 = self
                .tabs
                .iter()
                .skip(self.scroll_offset)
                .map(|t| t.label_width())
                .sum();
            let offset = area.width.saturating_sub(total_w) / 2;
            x = area.x.saturating_add(offset);
        }
        let right_reserve: u16 = 2;
        let max_x = area
            .x
            .saturating_add(area.width)
            .saturating_sub(right_reserve);

        let mut items: Vec<TabLayoutItem> = Vec::new();
        let mut show_right = false;

        for (i, tab) in self.tabs.iter().enumerate().skip(self.scroll_offset) {
            // Raised: non-closable tabs get one extra trailing space before │.
            // Underline: all tabs get 2 extra chars (one extra leading, one extra trailing).
            let w = tab.label_width()
                + if self.style == TabBandStyle::Raised && !tab.closable {
                    1
                } else if self.style == TabBandStyle::Underline {
                    2
                } else {
                    0
                };
            if x.saturating_add(w) > max_x {
                show_right = true;
                break;
            }
            let name_len = screen_width(&tab.name).min(u16::MAX as usize) as u16;
            let close_x = if tab.closable {
                // Underline: 2 leading spaces + name + 1 space → close at x+name+3
                // Others:    1 leading space  + name + 1 space → close at x+name+2
                Some(
                    x + name_len
                        + if self.style == TabBandStyle::Underline {
                            3
                        } else {
                            2
                        },
                )
            } else {
                None
            };
            items.push(TabLayoutItem {
                tab_index: i,
                x_start: x,
                x_end: x.saturating_add(w),
                close_x,
            });
            x = x.saturating_add(w);
        }

        TabLayout {
            items,
            show_left,
            show_right,
            left_x: area.x,
            right_x: area.x.saturating_add(area.width).saturating_sub(2),
        }
    }
}

struct TabLayoutItem {
    tab_index: usize,
    x_start: u16,
    x_end: u16,
    close_x: Option<u16>,
}

struct TabLayout {
    items: Vec<TabLayoutItem>,
    show_left: bool,
    show_right: bool,
    left_x: u16,
    right_x: u16,
}

// ---------------------------------------------------------------------------
// Trait impls
// ---------------------------------------------------------------------------

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for TabBand<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for TabBand<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        self.theme_binding.set_merged_theme(theme);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for TabBand<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }
    fn can_focus(&self) -> bool {
        !self.tabs.is_empty()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for TabBand<Id> {
    fn size_hint(&self) -> SizeHint {
        let h = self.band_height();
        let w: u16 = self.tabs.iter().map(|t| t.label_width()).sum::<u16>() + 4;
        let size = ComponentSize::new(w.max(10), h);
        SizeHint {
            min: size,
            preferred: size,
            max: None,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for TabBand<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme_binding.resolve(&ctx.theme);
        let tab_row_area = Rect::new(area.x, area.y, area.width, 1);
        let layout = self.compute_layout(tab_row_area);

        match self.style {
            TabBandStyle::Line => self.render_line_style(frame, tab_row_area, &layout, &theme),
            TabBandStyle::Flat => self.render_flat_style(frame, tab_row_area, &layout),
            TabBandStyle::Raised => self.render_raised_tabs(frame, tab_row_area, &layout, &theme),
            TabBandStyle::Underline => self.render_underline_tabs(frame, tab_row_area, &layout),
        }

        if self.show_separator && area.height >= 2 {
            let sep_area = Rect::new(area.x, area.y + 1, area.width, 1);
            match self.style {
                TabBandStyle::Flat => self.render_flat_separator(frame, sep_area),
                TabBandStyle::Raised => {
                    self.render_open_separator(frame, sep_area, &layout, &theme)
                }
                TabBandStyle::Underline => {
                    self.render_underline_separator(frame, sep_area, &layout)
                }
                _ => self.render_separator(frame, sep_area, &theme),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Render helpers shared across styles
// ---------------------------------------------------------------------------

impl<Id: Clone + Eq + Hash + 'static> TabBand<Id> {
    /// Fill a row with a solid background colour.
    fn fill_row(frame: &mut Frame<'_>, area: Rect, bg: Color) {
        let buf = frame.buffer_mut();
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_symbol(" ");
                cell.set_style(Style::default().bg(bg));
            }
        }
    }

    /// Draw a tab label + optional close button at `item.x_start`.
    fn draw_tab_label(
        frame: &mut Frame<'_>,
        area: Rect,
        item: &TabLayoutItem,
        name: &str,
        is_active: bool,
        tab_style: Style,
        close_x: Option<u16>,
        close_style: Style,
    ) {
        let buf = frame.buffer_mut();
        let label = format!(" {}", name);
        buf.set_string(item.x_start, area.y, &label, tab_style);
        let after_label = item.x_start + screen_width(&label).min(u16::MAX as usize) as u16;
        if let Some(cx) = close_x {
            buf.set_string(after_label, area.y, " ", tab_style);
            buf.set_string(
                cx,
                area.y,
                "\u{00D7}",
                if is_active { close_style } else { close_style },
            );
        } else {
            buf.set_string(after_label, area.y, " ", tab_style);
        }
    }

    // -----------------------------------------------------------------------
    // Line style — green primary block for active, dim-gray for inactive.
    // -----------------------------------------------------------------------
    fn render_line_style(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        layout: &TabLayout,
        theme: &Theme,
    ) {
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let primary = theme.fgbg_or_default(THEME_PRIMARY);
        let border_fg = self.border_fg(theme);

        let active_style = Style::default()
            .fg(primary.fg)
            .bg(primary.bg)
            .add_modifier(Modifier::BOLD);
        let inactive_style = Style::default().fg(Color::DarkGray).bg(normal.bg);
        let hover_style = Style::default()
            .fg(normal.fg)
            .bg(normal.bg)
            .add_modifier(Modifier::UNDERLINED);
        let close_active = Style::default().fg(Color::DarkGray).bg(primary.bg);
        let close_inactive = Style::default().fg(Color::DarkGray).bg(normal.bg);
        let close_hover_sty = Style::default().fg(Color::LightRed).bg(normal.bg);
        let arrow_on = Style::default().fg(border_fg).bg(normal.bg);
        let arrow_off = Style::default().fg(Color::DarkGray).bg(normal.bg);

        Self::fill_row(frame, area, normal.bg);
        let buf = frame.buffer_mut();

        if layout.show_left {
            buf.set_string(
                layout.left_x,
                area.y,
                "\u{2039} ",
                if self.hovered_left {
                    arrow_on
                } else {
                    arrow_off
                },
            );
        }
        if layout.show_right {
            buf.set_string(
                layout.right_x,
                area.y,
                " \u{203A}",
                if self.hovered_right {
                    arrow_on
                } else {
                    arrow_off
                },
            );
        }

        for item in &layout.items {
            let tab = &self.tabs[item.tab_index];
            let is_active = item.tab_index == self.active_index;
            let is_hovered = self.hovered_index == Some(item.tab_index);
            let tab_sty = if is_active {
                active_style
            } else if is_hovered {
                hover_style
            } else {
                inactive_style
            };
            let c_sty = if self.hovered_close == Some(item.tab_index) {
                close_hover_sty
            } else if is_active {
                close_active
            } else {
                close_inactive
            };
            Self::draw_tab_label(
                frame,
                area,
                item,
                &tab.name,
                is_active,
                tab_sty,
                item.close_x,
                c_sty,
            );
        }
    }

    // -----------------------------------------------------------------------
    // Flat style — dark-indigo band, bright-purple active block.
    // -----------------------------------------------------------------------
    fn render_flat_style(&self, frame: &mut Frame<'_>, area: Rect, layout: &TabLayout) {
        Self::fill_row(frame, area, FLAT_BAND_BG);
        let buf = frame.buffer_mut();

        let arrow_sty = Style::default().fg(FLAT_INACTIVE_FG).bg(FLAT_BAND_BG);
        let arrow_on = Style::default().fg(Color::White).bg(FLAT_BAND_BG);

        if layout.show_left {
            buf.set_string(
                layout.left_x,
                area.y,
                "\u{2039} ",
                if self.hovered_left {
                    arrow_on
                } else {
                    arrow_sty
                },
            );
        }
        if layout.show_right {
            buf.set_string(
                layout.right_x,
                area.y,
                " \u{203A}",
                if self.hovered_right {
                    arrow_on
                } else {
                    arrow_sty
                },
            );
        }

        for item in &layout.items {
            let tab = &self.tabs[item.tab_index];
            let is_active = item.tab_index == self.active_index;
            let is_hovered = self.hovered_index == Some(item.tab_index);

            let (fg, bg) = if is_active {
                (FLAT_ACTIVE_FG, FLAT_ACTIVE_BG)
            } else if is_hovered {
                (Color::White, FLAT_HOVER_BG)
            } else {
                (FLAT_INACTIVE_FG, FLAT_BAND_BG)
            };

            let mut tab_sty = Style::default().fg(fg).bg(bg);
            if is_active {
                tab_sty = tab_sty.add_modifier(Modifier::BOLD);
            }

            let c_sty = if self.hovered_close == Some(item.tab_index) {
                Style::default().fg(Color::LightRed).bg(bg)
            } else {
                Style::default().fg(FLAT_CLOSE_FG).bg(bg)
            };
            Self::draw_tab_label(
                frame,
                area,
                item,
                &tab.name,
                is_active,
                tab_sty,
                item.close_x,
                c_sty,
            );
        }
    }

    fn render_flat_separator(&self, frame: &mut Frame<'_>, area: Rect) {
        let sty = Style::default().fg(FLAT_SEP_FG);
        let buf = frame.buffer_mut();
        for x in area.x..area.x.saturating_add(area.width) {
            buf.set_string(x, area.y, "\u{2500}", sty);
        }
    }

    // -----------------------------------------------------------------------
    // Raised style — plain bg, white-bold active; separator gap is indicator.
    // No tab dividers: the open gap below the active tab does the visual work.
    // -----------------------------------------------------------------------
    fn render_raised_tabs(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        layout: &TabLayout,
        theme: &Theme,
    ) {
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let border_fg = self.border_fg(theme);

        let active_sty = Style::default()
            .fg(RAISED_ACTIVE_FG)
            .bg(normal.bg)
            .add_modifier(Modifier::BOLD);
        let inactive_sty = Style::default().fg(RAISED_INACTIVE_FG).bg(normal.bg);
        let hover_sty = Style::default().fg(RAISED_HOVER_FG).bg(normal.bg);
        let close_hover = Style::default().fg(Color::LightRed).bg(normal.bg);
        let close_sty = Style::default().fg(RAISED_CLOSE_FG).bg(normal.bg);
        let arrow_on = Style::default().fg(border_fg).bg(normal.bg);
        let arrow_off = Style::default().fg(Color::DarkGray).bg(normal.bg);

        Self::fill_row(frame, area, normal.bg);
        let buf = frame.buffer_mut();

        if layout.show_left {
            buf.set_string(
                layout.left_x,
                area.y,
                "\u{2039} ",
                if self.hovered_left {
                    arrow_on
                } else {
                    arrow_off
                },
            );
        }
        if layout.show_right {
            buf.set_string(
                layout.right_x,
                area.y,
                " \u{203A}",
                if self.hovered_right {
                    arrow_on
                } else {
                    arrow_off
                },
            );
        }

        let div_sty = Style::default().fg(border_fg);
        for item in &layout.items {
            let tab = &self.tabs[item.tab_index];
            let is_active = item.tab_index == self.active_index;
            let is_hovered = self.hovered_index == Some(item.tab_index);
            let tab_sty = if is_active {
                active_sty
            } else if is_hovered {
                hover_sty
            } else {
                inactive_sty
            };
            let c_sty = if self.hovered_close == Some(item.tab_index) {
                close_hover
            } else {
                close_sty
            };
            Self::draw_tab_label(
                frame,
                area,
                item,
                &tab.name,
                is_active,
                tab_sty,
                item.close_x,
                c_sty,
            );
            // │ divider at x_end - 1 (overwrites the trailing space of each tab slot)
            frame.buffer_mut().set_string(
                item.x_end.saturating_sub(1),
                area.y,
                "\u{2502}",
                div_sty,
            );
        }
    }

    /// Separator for the Raised style.
    ///
    /// Draws `─` across the full row except:
    ///   • space  for the gap under the active tab (x_start .. x_end - 1)
    ///   • `╯`    at x_start - 1  (closes the line before the active tab, if not first)
    ///   • `╰`    at x_end - 1    (opens the line after the active tab's divider)
    fn render_open_separator(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        layout: &TabLayout,
        theme: &Theme,
    ) {
        let border_fg = self.border_fg(theme);
        let normal = theme.fgbg_or_default(THEME_NORMAL);
        let line_sty = Style::default().fg(border_fg);
        let gap_sty = Style::default().fg(normal.fg).bg(normal.bg);

        let active_item = layout
            .items
            .iter()
            .find(|i| i.tab_index == self.active_index);

        let buf = frame.buffer_mut();
        for x in area.x..area.x.saturating_add(area.width) {
            if let Some(active) = active_item {
                if active.x_start > area.x && x + 1 == active.x_start {
                    // ╯ closes the separator just before the active tab
                    buf.set_string(x, area.y, "\u{256F}", line_sty);
                } else if x >= active.x_start && x + 1 < active.x_end {
                    // gap — open bottom under the active tab label
                    buf.set_string(x, area.y, " ", gap_sty);
                } else if x + 1 == active.x_end {
                    // ╰ re-opens the separator at the active tab's right divider
                    buf.set_string(x, area.y, "\u{2570}", line_sty);
                } else {
                    buf.set_string(x, area.y, "\u{2500}", line_sty); // ─
                }
            } else {
                buf.set_string(x, area.y, "\u{2500}", line_sty); // ─
            }
        }
    }

    // -----------------------------------------------------------------------
    // Underline style — transparent bg; padded labels; accent ─ under active.
    // -----------------------------------------------------------------------
    fn render_underline_tabs(&self, frame: &mut Frame<'_>, area: Rect, layout: &TabLayout) {
        let buf = frame.buffer_mut();

        let arrow_on = Style::default().fg(UL_HOVER_FG);
        let arrow_off = Style::default().fg(UL_INACTIVE_FG);

        if layout.show_left {
            buf.set_string(
                layout.left_x,
                area.y,
                "\u{2039} ",
                if self.hovered_left {
                    arrow_on
                } else {
                    arrow_off
                },
            );
        }
        if layout.show_right {
            buf.set_string(
                layout.right_x,
                area.y,
                " \u{203A}",
                if self.hovered_right {
                    arrow_on
                } else {
                    arrow_off
                },
            );
        }

        for item in &layout.items {
            let tab = &self.tabs[item.tab_index];
            let is_active = item.tab_index == self.active_index;
            let is_hovered = self.hovered_index == Some(item.tab_index);

            let fg = if is_active {
                UL_ACTIVE_FG
            } else if is_hovered {
                UL_HOVER_FG
            } else {
                UL_INACTIVE_FG
            };
            let mut sty = Style::default().fg(fg);
            if is_active {
                sty = sty.add_modifier(Modifier::BOLD);
            }

            // Leading double-space + name
            let label = format!("  {}", tab.name);
            buf.set_string(item.x_start, area.y, &label, sty);
            let after_name = item.x_start + screen_width(&label).min(u16::MAX as usize) as u16;

            if let Some(cx) = item.close_x {
                buf.set_string(after_name, area.y, " ", sty);
                let c_sty = if self.hovered_close == Some(item.tab_index) {
                    Style::default().fg(Color::LightRed)
                } else {
                    Style::default().fg(UL_CLOSE_FG)
                };
                buf.set_string(cx, area.y, "\u{00D7}", c_sty);
                buf.set_string(cx + 1, area.y, " ", sty);
            } else {
                // Two trailing spaces
                buf.set_string(after_name, area.y, "  ", sty);
            }
        }
    }

    fn render_underline_separator(&self, frame: &mut Frame<'_>, area: Rect, layout: &TabLayout) {
        let buf = frame.buffer_mut();
        let active_item = layout
            .items
            .iter()
            .find(|i| i.tab_index == self.active_index);
        for x in area.x..area.x.saturating_add(area.width) {
            let sty = if let Some(active) = active_item {
                if x >= active.x_start && x < active.x_end {
                    Style::default().fg(UL_ACCENT)
                } else {
                    Style::default().fg(UL_DIM_LINE)
                }
            } else {
                Style::default().fg(UL_DIM_LINE)
            };
            buf.set_string(x, area.y, "\u{2500}", sty);
        }
    }

    fn render_separator(&self, frame: &mut Frame<'_>, area: Rect, theme: &Theme) {
        let sty = Style::default().fg(self.border_fg(theme));
        let buf = frame.buffer_mut();
        for x in area.x..area.x.saturating_add(area.width) {
            buf.set_string(x, area.y, "\u{2500}", sty);
        }
    }
}

// ---------------------------------------------------------------------------
// Event handling
// ---------------------------------------------------------------------------

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> HandleEvent for TabBand<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        if area.width == 0 || area.height == 0 {
            return EventResult::Bubble;
        }
        let tab_row = Rect::new(area.x, area.y, area.width, 1);
        let layout = self.compute_layout(tab_row);

        match event {
            UiRawEvent::MouseMove { column, row } => {
                if row != area.y {
                    self.hovered_index = None;
                    self.hovered_close = None;
                    self.hovered_left = false;
                    self.hovered_right = false;
                    return EventResult::Bubble;
                }
                self.hovered_left = layout.show_left && column < layout.left_x + 2;
                self.hovered_right = layout.show_right && column >= layout.right_x;
                self.hovered_close = None;
                self.hovered_index = None;
                for item in &layout.items {
                    if column >= item.x_start && column < item.x_end {
                        self.hovered_index = Some(item.tab_index);
                        if let Some(cx) = item.close_x {
                            if column == cx {
                                self.hovered_close = Some(item.tab_index);
                                self.hovered_index = None;
                            }
                        }
                        break;
                    }
                }
                EventResult::Handled
            }
            UiRawEvent::MouseDown { column, row } if row == area.y => {
                if layout.show_left && column < layout.left_x + 2 {
                    if self.scroll_offset > 0 {
                        self.scroll_offset -= 1;
                    }
                    return EventResult::Handled;
                }
                if layout.show_right && column >= layout.right_x {
                    self.scroll_offset += 1;
                    return EventResult::Handled;
                }
                for item in &layout.items {
                    if column >= item.x_start && column < item.x_end {
                        if let Some(cx) = item.close_x {
                            if column == cx {
                                bus.publish(UiAction::ComponentEvent {
                                    id: self.id.clone().into(),
                                    component: UiComponentType::TabBand,
                                    event: UiComponentEvent::CloseRequested,
                                    payload: UiActionPayload::default()
                                        .with_item_id(self.tabs[item.tab_index].id.clone()),
                                });
                                return EventResult::Handled;
                            }
                        }
                        let tab_id = self.tabs[item.tab_index].id.clone();
                        self.active_index = item.tab_index;
                        bus.publish(UiAction::ComponentEvent {
                            id: self.id.clone().into(),
                            component: UiComponentType::TabBand,
                            event: UiComponentEvent::Selected,
                            payload: UiActionPayload::default().with_item_id(tab_id),
                        });
                        return EventResult::Handled;
                    }
                }
                EventResult::Bubble
            }
            UiRawEvent::KeyPress(key) if self.focused => {
                use crossterm::event::KeyCode;
                match key.code {
                    KeyCode::Left if self.active_index > 0 => {
                        self.active_index -= 1;
                        self.ensure_active_visible(area.width);
                        let tab_id = self.tabs[self.active_index].id.clone();
                        bus.publish(UiAction::ComponentEvent {
                            id: self.id.clone().into(),
                            component: UiComponentType::TabBand,
                            event: UiComponentEvent::Selected,
                            payload: UiActionPayload::default().with_item_id(tab_id),
                        });
                        EventResult::Handled
                    }
                    KeyCode::Right if self.active_index + 1 < self.tabs.len() => {
                        self.active_index += 1;
                        self.ensure_active_visible(area.width);
                        let tab_id = self.tabs[self.active_index].id.clone();
                        bus.publish(UiAction::ComponentEvent {
                            id: self.id.clone().into(),
                            component: UiComponentType::TabBand,
                            event: UiComponentEvent::Selected,
                            payload: UiActionPayload::default().with_item_id(tab_id),
                        });
                        EventResult::Handled
                    }
                    _ => EventResult::Bubble,
                }
            }
            _ => EventResult::Bubble,
        }
    }
}
