use std::hash::Hash;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::{Block, Gauge};
use ratatui::Frame;

use crate::components::border::{BorderPreset, BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::components::padding::{inset_rect, Padding};
use crate::themes::{Theme, THEME_BORDER, THEME_BORDER_FOCUS, THEME_PRIMARY};
use crate::traits::{
    Component, ComponentContext, ComponentSize, ComponentValue, EventResult, Focusable, GetValue,
    HandleEvent, Identified, Render, SetValue, SizeConstraint, ThemeBinding, ThemeOverrideSet, Themed, UiRawEvent,
};

#[derive(Clone, Debug)]
struct ProgressBarState {
    pub value: f64,
    pub range_start: f64,
    pub range_end: f64,
    pub progress_source: Option<Arc<AtomicU16>>,
    pub gauge_style: Style,
    pub gradient: Option<(Color, Color)>,
    pub padding: Padding,
}

#[derive(Clone, Debug)]
pub struct ProgressBar<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: ProgressBarState,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    theme_binding: ThemeBinding,
    overrides: ThemeOverrideSet,
}

const OVERRIDE_GAUGE_STYLE: &str = "gauge_style";
const OVERRIDE_PADDING: &str = "padding";

impl<Id: Clone + Eq + Hash + 'static> ProgressBar<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: ProgressBarState {
                value: 0.0,
                range_start: 0.0,
                range_end: 100.0,
                progress_source: None,
                gauge_style: Style::default(),
                gradient: None,
                padding: Padding::default(),
            },
            chrome: ControlChrome::from_style(BorderStyle::from_preset(BorderPreset::None))
                .with_theme_prefix("system.progress.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            theme_binding: ThemeBinding::default(),
            overrides: ThemeOverrideSet::default(),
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

    pub fn with_value(mut self, value: impl Into<ComponentValue>) -> Self {
        let _ = SetValue::set_value(&mut self, value.into());
        self
    }

    pub fn with_progress(mut self, progress_percent: u16) -> Self {
        self.state.value = progress_percent.min(100) as f64;
        self
    }

    pub fn set_value_direct(&mut self, value: impl Into<ComponentValue>) -> bool {
        SetValue::set_value(self, value.into())
    }

    pub fn set_progress(&mut self, progress_percent: u16) {
        self.state.value = progress_percent.min(100) as f64;
    }

    pub fn with_progress_source(mut self, progress_source: Arc<AtomicU16>) -> Self {
        self.state.progress_source = Some(progress_source);
        self
    }

    pub fn with_range(
        mut self,
        start: impl Into<ComponentValue>,
        end: impl Into<ComponentValue>,
    ) -> Self {
        let _ = self.set_range(start, end);
        self
    }

    pub fn set_range(
        &mut self,
        start: impl Into<ComponentValue>,
        end: impl Into<ComponentValue>,
    ) -> bool {
        let Some(start) = start.into().as_f64() else {
            return false;
        };
        let Some(end) = end.into().as_f64() else {
            return false;
        };
        if end <= start {
            return false;
        }
        self.state.range_start = start;
        self.state.range_end = end;
        self.state.value = self.state.value.clamp(start, end);
        true
    }

    pub fn range(&self) -> (ComponentValue, ComponentValue) {
        (
            numeric_or_decimal(self.state.range_start),
            numeric_or_decimal(self.state.range_end),
        )
    }

    pub fn with_border(mut self, border: BorderStyle) -> Self {
        self.chrome.set_visual(border);
        self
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

    pub fn with_gauge_style(mut self, gauge_style: Style) -> Self {
        self.state.gauge_style = gauge_style;
        self.overrides.mark(OVERRIDE_GAUGE_STYLE);
        self
    }

    pub fn with_gradient(mut self, start: Color, end: Color) -> Self {
        self.state.gradient = Some((start, end));
        self
    }

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
        self.overrides.mark(OVERRIDE_PADDING);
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
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for ProgressBar<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for ProgressBar<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for ProgressBar<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn can_focus(&self) -> bool {
        false
    }
}

impl<Id: Clone + Eq + Hash + 'static> HandleEvent for ProgressBar<Id> {
    fn handle_event(&mut self, _area: Rect, event: UiRawEvent, _bus: &mut EventBus) -> EventResult {
        match event {
            _ => EventResult::Bubble,
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for ProgressBar<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(resolved_theme.clone());
        if let Some(progress_source) = &resolved.state.progress_source {
            resolved.state.value = progress_source.load(Ordering::Relaxed) as f64;
        }
        let outer = inset_rect(area, resolved.state.padding.margin);
        if outer.width == 0 || outer.height == 0 {
            return;
        }

        let border = if resolved.focused {
            resolved
                .chrome
                .resolved_visual(&resolved_theme, true, false)
        } else {
            resolved
                .chrome
                .resolved_visual(&resolved_theme, false, false)
        }
        .with_title(resolved.chrome.border().title_text().unwrap_or(""));
        let Some(content_area) =
            border.content_area_with_title(outer, resolved.chrome.border().title_text().is_some())
        else {
            return;
        };
        if !border.has_border() && resolved.chrome.border().title_text().is_some() {
            let title = Block::default().title(resolved.chrome.border().title_text().unwrap_or(""));
            frame.render_widget(title, outer);
        } else if border.render(frame, outer).is_none() {
            return;
        }

        let inner = inset_rect(content_area, resolved.state.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }

        let gauge_row = Rect::new(inner.x, inner.y, inner.width, 1);
        let percent = resolved.progress_percent();
        if let Some((start, end)) = resolved.state.gradient {
            render_gradient_gauge(frame, gauge_row, percent, start, end, resolved.state.gauge_style);
        } else {
            let gauge = Gauge::default()
                .percent(percent)
                .gauge_style(resolved.state.gauge_style);
            frame.render_widget(gauge, gauge_row);
        }
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for ProgressBar<Id> {
fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
        let mut height = 1u16
            .saturating_add(self.state.padding.padding.top)
            .saturating_add(self.state.padding.padding.bottom)
            .saturating_add(self.state.padding.margin.top)
            .saturating_add(self.state.padding.margin.bottom);
        let mut width = 12u16
            .saturating_add(self.state.padding.padding.left)
            .saturating_add(self.state.padding.padding.right)
            .saturating_add(self.state.padding.margin.left)
            .saturating_add(self.state.padding.margin.right);

        if self.chrome.visual().has_border() {
            width = width.saturating_add(2);
            height = height.saturating_add(2);
        } else if self.chrome.border().title_text().is_some() {
            height = height.saturating_add(1);
        }

        self.size_constraint
            .apply_to(ComponentSize::new(width.max(1), height.max(1)))
    
        })
    }}

impl<Id: Clone + Eq + Hash + 'static> ProgressBar<Id> {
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
        if !self.overrides.has(OVERRIDE_GAUGE_STYLE) {
            self.state.gauge_style = Style::default().fg(theme.fgbg_or_default(THEME_PRIMARY).bg);
        }
    }

    fn progress_percent(&self) -> u16 {
        let span = self.state.range_end - self.state.range_start;
        if span <= 0.0 {
            return 0;
        }

        let value = self.state.value.clamp(self.state.range_start, self.state.range_end);
        let fraction = ((value - self.state.range_start) / span).clamp(0.0, 1.0);
        (fraction * 100.0).round() as u16
    }
}

impl<Id: Clone + Eq + Hash + 'static> SetValue for ProgressBar<Id> {
    fn set_value(&mut self, value: ComponentValue) -> bool {
        let Some(value) = value.as_f64() else {
            return false;
        };
        self.state.value = value.clamp(self.state.range_start, self.state.range_end);
        true
    }
}

impl<Id: Clone + Eq + Hash + 'static> GetValue for ProgressBar<Id> {
    fn value(&self) -> ComponentValue {
        numeric_or_decimal(self.state.value)
    }
}

fn render_gradient_gauge(
    frame: &mut Frame<'_>,
    area: Rect,
    percent: u16,
    start: Color,
    end: Color,
    gauge_style: Style,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let total_eighths = area.width as u32 * 8;
    let filled_eighths = (total_eighths * percent as u32) / 100;
    let empty_bg = gauge_style.bg.unwrap_or(Color::Black);
    let empty_fg = gauge_style.fg.unwrap_or(Color::White);
    let buf = frame.buffer_mut();

    for offset in 0..area.width {
        let x = area.x + offset;
        let cell_eighths_start = offset as u32 * 8;
        let cell_fill = filled_eighths.saturating_sub(cell_eighths_start).min(8) as u8;
        let bg = if cell_fill > 0 {
            gradient_color(start, end, offset, area.width.max(1))
        } else {
            empty_bg
        };
        let fg = if cell_fill > 0 {
            bg
        } else {
            empty_fg
        };
        let cell = &mut buf[(x, area.y)];
        cell.set_symbol(progress_glyph(cell_fill));
        cell.set_style(Style::default().bg(empty_bg).fg(fg));
    }
}

fn progress_glyph(fill_eighths: u8) -> &'static str {
    match fill_eighths {
        0 => " ",
        1 => "▏",
        2 => "▎",
        3 => "▍",
        4 => "▌",
        5 => "▋",
        6 => "▊",
        7 => "▉",
        _ => "█",
    }
}

fn gradient_color(start: Color, end: Color, index: u16, total: u16) -> Color {
    let (sr, sg, sb) = color_to_rgb(start);
    let (er, eg, eb) = color_to_rgb(end);
    let max_index = total.saturating_sub(1).max(1) as i32;
    let idx = index.min(total.saturating_sub(1)) as i32;

    let lerp = |a: u8, b: u8| -> u8 {
        let a = a as i32;
        let b = b as i32;
        (a + ((b - a) * idx / max_index)) as u8
    };

    Color::Rgb(lerp(sr, er), lerp(sg, eg), lerp(sb, eb))
}

fn color_to_rgb(color: Color) -> (u8, u8, u8) {
    match color {
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Black => (0, 0, 0),
        Color::Red => (128, 0, 0),
        Color::Green => (0, 128, 0),
        Color::Yellow => (128, 128, 0),
        Color::Blue => (0, 0, 128),
        Color::Magenta => (128, 0, 128),
        Color::Cyan => (0, 128, 128),
        Color::Gray => (192, 192, 192),
        Color::DarkGray => (128, 128, 128),
        Color::LightRed => (255, 0, 0),
        Color::LightGreen => (0, 255, 0),
        Color::LightYellow => (255, 255, 0),
        Color::LightBlue => (0, 0, 255),
        Color::LightMagenta => (255, 0, 255),
        Color::LightCyan => (0, 255, 255),
        Color::White => (255, 255, 255),
        Color::Indexed(index) => indexed_color_to_rgb(index),
        Color::Reset => (0, 0, 0),
    }
}

fn indexed_color_to_rgb(index: u8) -> (u8, u8, u8) {
    match index {
        0..=15 => color_to_rgb(match index {
            0 => Color::Black,
            1 => Color::Red,
            2 => Color::Green,
            3 => Color::Yellow,
            4 => Color::Blue,
            5 => Color::Magenta,
            6 => Color::Cyan,
            7 => Color::Gray,
            8 => Color::DarkGray,
            9 => Color::LightRed,
            10 => Color::LightGreen,
            11 => Color::LightYellow,
            12 => Color::LightBlue,
            13 => Color::LightMagenta,
            14 => Color::LightCyan,
            _ => Color::White,
        }),
        16..=231 => {
            let index = index - 16;
            let r = index / 36;
            let g = (index % 36) / 6;
            let b = index % 6;
            let scale = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            (scale(r), scale(g), scale(b))
        }
        232..=255 => {
            let gray = 8 + (index - 232) * 10;
            (gray, gray, gray)
        }
    }
}

fn numeric_or_decimal(value: f64) -> ComponentValue {
    if value.fract() == 0.0 {
        ComponentValue::Numeric(value as i64)
    } else {
        ComponentValue::Decimal(value)
    }
}


use crate::system::EventBus;

