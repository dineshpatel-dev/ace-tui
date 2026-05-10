use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::components::border::{BorderStyle, BorderType};
use crate::components::padding::inset_rect;
use crate::themes::{
    THEME_TOOLTIP, THEME_TOOLTIP_BORDER, THEME_TOOLTIP_BORDER_TYPE, THEME_TOOLTIP_DELAY_MS,
    THEME_TOOLTIP_PADDING, Theme,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TooltipBehavior {
    pub text: Option<String>,
    pub delay_ms: Option<u16>,
}

impl TooltipBehavior {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn with_delay_ms(mut self, delay_ms: u16) -> Self {
        self.delay_ms = Some(delay_ms);
        self
    }

    pub fn target_at<Id: Clone>(
        &self,
        id: Id,
        area: Rect,
        column: u16,
        row: u16,
    ) -> Option<TooltipTarget<Id>> {
        self.target_where(id, area, point_in_rect(column, row, area))
    }

    pub fn target_where<Id: Clone>(
        &self,
        id: Id,
        area: Rect,
        matches: bool,
    ) -> Option<TooltipTarget<Id>> {
        if !matches {
            return None;
        }
        Some(TooltipTarget {
            id,
            text: self.text.clone()?,
            area,
            delay_ms: self.delay_ms,
            item_id: None,
            row: None,
            column: None,
        })
    }

    pub fn target_with_meta<Id: Clone>(
        &self,
        id: Id,
        area: Rect,
        matches: bool,
        item_id: Option<String>,
        row: Option<usize>,
        column: Option<usize>,
    ) -> Option<TooltipTarget<Id>> {
        if !matches {
            return None;
        }
        Some(TooltipTarget {
            id,
            text: self.text.clone()?,
            area,
            delay_ms: self.delay_ms,
            item_id,
            row,
            column,
        })
    }
}

pub type TooltipConfig = TooltipBehavior;

#[derive(Clone, Debug)]
pub struct TooltipTarget<Id> {
    pub id: Id,
    pub text: String,
    /// Used by `render_tooltip` to position the popup (x = cursor column).
    /// Equality comparison ignores `area.x` / `area.width` so horizontal
    /// cursor movement within the same logical target does not reset the
    /// pending-tooltip timer.
    pub area: Rect,
    pub delay_ms: Option<u16>,
    pub item_id: Option<String>,
    pub row: Option<usize>,
    pub column: Option<usize>,
}

impl<Id: PartialEq> PartialEq for TooltipTarget<Id> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.text == other.text
            && self.area.y == other.area.y
            && self.area.height == other.area.height
            && self.delay_ms == other.delay_ms
            && self.item_id == other.item_id
            && self.row == other.row
            && self.column == other.column
    }
}

impl<Id: Eq> Eq for TooltipTarget<Id> {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PendingTooltip<Id> {
    target: TooltipTarget<Id>,
    since: Instant,
    fired: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveTooltip<Id> {
    pub id: Id,
    pub text: String,
    pub area: Rect,
}

#[derive(Clone, Debug)]
pub struct TooltipManager<Id> {
    pending: Option<PendingTooltip<Id>>,
    active: Option<ActiveTooltip<Id>>,
}

impl<Id> Default for TooltipManager<Id> {
    fn default() -> Self {
        Self {
            pending: None,
            active: None,
        }
    }
}

impl<Id: Clone + Eq> TooltipManager<Id> {
    /// Update the hover target. Returns `true` if an active (visible) tooltip
    /// was cleared, meaning the display changed and a redraw is required.
    pub fn update_hover(&mut self, target: Option<TooltipTarget<Id>>, now: Instant) -> bool {
        let was_active = self.active.is_some();
        match (&self.pending, target) {
            (Some(pending), Some(target)) if pending.target == target => return false,
            (_, Some(target)) => {
                self.pending = Some(PendingTooltip {
                    target,
                    since: now,
                    fired: false,
                });
                self.active = None;
            }
            (_, None) => {
                self.pending = None;
                self.active = None;
            }
        }
        was_active && self.active.is_none()
    }

    pub fn tick(&mut self, now: Instant, theme: &Theme) -> Option<TooltipTarget<Id>> {
        let pending = self.pending.as_mut()?;
        if pending.fired {
            return None;
        }
        let delay_ms = pending
            .target
            .delay_ms
            .unwrap_or_else(|| theme.u16_or_default(THEME_TOOLTIP_DELAY_MS, 900));
        if now.duration_since(pending.since) >= Duration::from_millis(delay_ms as u64) {
            pending.fired = true;
            return Some(pending.target.clone());
        }
        None
    }

    pub fn show(&mut self, id: Id, text: impl Into<String>, area: Rect) {
        self.active = Some(ActiveTooltip {
            id,
            text: text.into(),
            area,
        });
    }

    pub fn hide(&mut self) {
        self.active = None;
        self.pending = None;
    }

    pub fn is_showing(&self) -> bool {
        self.active.is_some()
    }

    pub fn active(&self) -> Option<&ActiveTooltip<Id>> {
        self.active.as_ref()
    }
}

pub fn render_tooltip<Id>(
    screen: Rect,
    buf: &mut Buffer,
    theme: &Theme,
    tooltip: &ActiveTooltip<Id>,
) {
    let colors = theme.fgbg_or_default(THEME_TOOLTIP);
    let border_colors = theme.fgbg_or_default(THEME_TOOLTIP_BORDER);
    let padding = theme.padding_or_default(THEME_TOOLTIP_PADDING);
    let border_type =
        BorderType::from_theme_value(&theme.text_or_default(THEME_TOOLTIP_BORDER_TYPE, "rounded"));
    let border = BorderStyle::new()
        .with_border_type(border_type)
        .with_style(Style::default().fg(border_colors.fg).bg(border_colors.bg));

    let text_width = tooltip.text.chars().count().min(u16::MAX as usize) as u16;
    let width = text_width
        .saturating_add(padding.padding.left)
        .saturating_add(padding.padding.right)
        .saturating_add(if border.has_border() { 2 } else { 0 })
        .max(1)
        .min(screen.width.max(1));
    let height = 1u16
        .saturating_add(padding.padding.top)
        .saturating_add(padding.padding.bottom)
        .saturating_add(if border.has_border() { 2 } else { 0 })
        .max(1)
        .min(screen.height.max(1));

    let mut x = tooltip.area.x;
    if x.saturating_add(width) > screen.x.saturating_add(screen.width) {
        x = screen.x.saturating_add(screen.width).saturating_sub(width);
    }
    let preferred_y = tooltip.area.y.saturating_add(tooltip.area.height);
    let y = if preferred_y.saturating_add(height) <= screen.y.saturating_add(screen.height) {
        preferred_y
    } else {
        tooltip.area.y.saturating_sub(height)
    };

    let tooltip_area = Rect::new(x, y, width, height);
    let Some(inner) = border.render_buffer(buf, tooltip_area) else {
        return;
    };
    let inner = inset_rect(inner, padding.padding);
    buf.set_style(tooltip_area, Style::default().fg(colors.fg).bg(colors.bg));
    Paragraph::new(Line::from(Span::styled(
        tooltip.text.clone(),
        Style::default().fg(colors.fg).bg(colors.bg),
    )))
    .render(inner, buf);
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}
