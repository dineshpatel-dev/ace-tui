use std::hash::Hash;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::components::border::{BorderStyle, BorderType};
use crate::components::stacked_pane::StackedPane;
use crate::components::tab_band::{TabBand, TabBandStyle};
use crate::system::{EventBus, Id as CoreId};
use crate::themes::{THEME_BORDER, THEME_BORDER_FOCUS, Theme};
use crate::traits::{
    Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent, Identified,
    Render, SizeConstraint, SizeHint, ThemeBinding, Themed, UiAction, UiComponentEvent,
    UiComponentType, UiRawEvent, Widget,
};

// ---------------------------------------------------------------------------
// TabFrameBorder — open-top border for the Raised tab style.
//
// Renders only:
//   ╭          ← top-left corner; no ─ bar; no top-right corner
//   │  ...  │  ← left + right bars from row 1 onward
//   ╰──────╯   ← full bottom bar
//
// The tab band occupies row 0 alongside the ╭ corner so no row is wasted on a
// pure decorative bar.  Callers inject an instance via TabbedPane::with_tab_style.
// ---------------------------------------------------------------------------
pub struct TabFrameBorder {
    border_type: BorderType,
    style: Style,
}

impl TabFrameBorder {
    pub fn new(border_type: BorderType) -> Self {
        Self {
            border_type,
            style: Style::default(),
        }
    }

    pub fn with_style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    pub fn clone_with_style(&self, style: Style) -> Self {
        Self {
            border_type: self.border_type,
            style,
        }
    }

    pub fn border_type(&self) -> BorderType {
        self.border_type
    }

    /// Inner area: left/right shrunk by 1, bottom shrunk by 1, top NOT shrunk.
    /// Tab band fills the top row starting one column in (next to the ╭).
    pub fn inner_area(&self, area: Rect) -> Rect {
        Rect::new(
            area.x + 1,
            area.y,
            area.width.saturating_sub(2),
            area.height.saturating_sub(1),
        )
    }

    pub fn render(&self, frame: &mut Frame<'_>, area: Rect) {
        if area.width < 2 || area.height < 2 {
            return;
        }
        let buf = frame.buffer_mut();
        let sty = self.style;
        let h = area.height;
        let w = area.width;
        let bt = self.border_type;

        // ╭ at row 1 (top-left corner of content box), │ for rows 2..h-1
        let vert = bt.vertical_symbol();
        buf.set_string(area.x, area.y + 1, bt.top_left_corner_symbol(), sty);
        for row in 2..h.saturating_sub(1) {
            buf.set_string(area.x, area.y + row, vert, sty);
        }

        // │ on right: rows 1..h-1 only — tab row (row 0) has no outer border
        for row in 1..h.saturating_sub(1) {
            buf.set_string(area.x + w - 1, area.y + row, vert, sty);
        }

        // ╰──────╯ at bottom
        let horiz = bt.horizontal_symbol();
        buf.set_string(area.x, area.y + h - 1, bt.bottom_left_corner_symbol(), sty);
        for col in 1..w.saturating_sub(1) {
            buf.set_string(area.x + col, area.y + h - 1, horiz, sty);
        }
        buf.set_string(
            area.x + w - 1,
            area.y + h - 1,
            bt.bottom_right_symbol(),
            sty,
        );
    }
}

// ---------------------------------------------------------------------------
// TabbedPane
// ---------------------------------------------------------------------------
pub struct TabbedPane<Id: Clone + Eq + Hash + Into<CoreId> + 'static> {
    pub id: Id,
    tab_band: TabBand<CoreId>,
    stack: StackedPane,
    tabs_id: CoreId,
    border: BorderStyle,
    /// Set when TabBandStyle::Raised is used; replaces `border` rendering.
    tab_frame_border: Option<TabFrameBorder>,
    focused: bool,
    size_constraint: SizeConstraint,
    theme_binding: ThemeBinding,
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> TabbedPane<Id> {
    pub fn new(id: Id) -> Self {
        let core: CoreId = id.clone().into();
        let tabs_id = core.with_suffix("tabs");
        let panes_id = core.with_suffix("panes");
        Self {
            id,
            tab_band: TabBand::new(tabs_id.clone()),
            stack: StackedPane::new(panes_id),
            tabs_id,
            border: BorderStyle::new().with_border_type(BorderType::None),
            tab_frame_border: None,
            focused: false,
            size_constraint: SizeConstraint::default(),
            theme_binding: ThemeBinding::default(),
        }
    }

    /// Set the tab band style.  `Raised` automatically injects a `TabFrameBorder`
    /// so the outer border matches the open-top visual.  `Underline` removes the
    /// outer border entirely — the accent line is the only visual frame.
    pub fn with_tab_style(mut self, style: TabBandStyle) -> Self {
        if style == TabBandStyle::Raised {
            let bt = self.border.border_type();
            self.tab_frame_border = Some(TabFrameBorder::new(bt));
        } else if style == TabBandStyle::Underline {
            self.tab_frame_border = None;
            // Force no border so the theme cannot restore it.
            self.border = BorderStyle::new().with_border_type(BorderType::None);
        } else {
            self.tab_frame_border = None;
        }
        self.tab_band.style = style;
        self
    }

    pub fn with_separator(mut self, show: bool) -> Self {
        self.tab_band.show_separator = show;
        self
    }

    pub fn with_border(mut self, border: BorderStyle) -> Self {
        // If a TabFrameBorder was already injected (Raised style), update its type too.
        if let Some(tfb) = &self.tab_frame_border {
            self.tab_frame_border =
                Some(TabFrameBorder::new(border.border_type()).with_style(tfb.style));
        }
        self.border = border;
        self
    }

    pub fn with_no_border(self) -> Self {
        self.with_border(BorderStyle::new().with_border_type(BorderType::None))
    }

    pub fn with_width(mut self, w: u16) -> Self {
        self.size_constraint = self.size_constraint.with_width(w);
        self
    }

    pub fn with_height(mut self, h: u16) -> Self {
        self.size_constraint = self.size_constraint.with_height(h);
        self
    }

    pub fn add_tab(
        &mut self,
        tab_id: Id,
        name: impl Into<String>,
        closable: bool,
        pane: Box<dyn Widget>,
    ) {
        let core_tab: CoreId = tab_id.into();
        self.tab_band.add_tab(core_tab.clone(), name, closable);
        self.stack.push(core_tab, pane);
    }

    pub fn remove_tab(&mut self, tab_id: &Id) {
        let core: CoreId = tab_id.clone().into();
        self.tab_band.remove_tab(&core);
        self.stack.remove(&core);
    }

    pub fn set_active_tab(&mut self, tab_id: &Id) {
        let core: CoreId = tab_id.clone().into();
        self.tab_band.set_active_by_id(&core);
        self.stack.set_active_by_id(&core);
    }

    pub fn tabs_id(&self) -> &CoreId {
        &self.tabs_id
    }

    fn inner_area(&self, area: Rect) -> Rect {
        if let Some(tfb) = &self.tab_frame_border {
            tfb.inner_area(area)
        } else if self.border.has_border() {
            Rect::new(
                area.x + 1,
                area.y + 1,
                area.width.saturating_sub(2),
                area.height.saturating_sub(2),
            )
        } else {
            area
        }
    }

    fn band_height(&self) -> u16 {
        self.tab_band.band_height()
    }

    fn patch_separator_junctions(&self, frame: &mut Frame<'_>, inner: Rect) {
        if !self.tab_band.show_separator {
            return;
        }
        let (border_type, border_style) = if let Some(tfb) = &self.tab_frame_border {
            (tfb.border_type(), tfb.style)
        } else if self.border.has_border() {
            (self.border.border_type(), self.border.style())
        } else {
            return;
        };

        let sep_y = inner.y + 1;
        if sep_y >= inner.y + inner.height {
            return;
        }
        let outer_left_x = inner.x.saturating_sub(1);
        let outer_right_x = inner.x.saturating_add(inner.width);
        let buf = frame.buffer_mut();

        let (left_char, right_char) = match border_type {
            BorderType::Double => ("\u{2560}", "\u{2563}"),
            _ => ("\u{251C}", "\u{2524}"),
        };
        buf.set_string(outer_left_x, sep_y, left_char, border_style);
        buf.set_string(outer_right_x, sep_y, right_char, border_style);
    }

    /// For Raised style: where the separator meets the right outer border, patch `┤`.
    fn patch_raised_right_junction(&self, frame: &mut Frame<'_>, inner: Rect, border_style: Style) {
        if !self.tab_band.show_separator {
            return;
        }
        let sep_y = inner.y + 1;
        if sep_y >= inner.y + inner.height {
            return;
        }
        let right_x = inner.x.saturating_add(inner.width); // = area.x + area.width - 1
        let bt = self
            .tab_frame_border
            .as_ref()
            .map(|t| t.border_type())
            .unwrap_or(BorderType::Rounded);
        let ch = bt.top_right_corner_symbol(); // ╮ for Rounded — separator goes left, border continues down
        frame
            .buffer_mut()
            .set_string(right_x, sep_y, ch, border_style);
    }

    fn set_outer_focus(&mut self, focused: bool) {
        self.focused = focused;
        self.tab_band.outer_focused = focused;
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Identified<Id> for TabbedPane<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Themed for TabbedPane<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        self.theme_binding.set_merged_theme(theme.clone());
        self.tab_band.apply_theme(theme.clone());
        self.stack.apply_theme(theme);
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Focusable for TabbedPane<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.set_outer_focus(focused);
    }
    fn focus_first(&mut self) {
        self.set_outer_focus(true);
        self.tab_band.set_focused(true);
        self.stack.set_focused(false);
    }
    fn focus_last(&mut self) {
        self.set_outer_focus(true);
        self.tab_band.set_focused(false);
        self.stack.focus_last();
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Component for TabbedPane<Id> {
    fn size_hint(&self) -> SizeHint {
        let stack_hint = self.stack.size_hint();
        // Raised: only left+right cols (2) + bottom row (1); no wasted top row.
        let (border_extra_w, border_extra_h) = if self.tab_frame_border.is_some() {
            (2u16, 1u16)
        } else if self.border.has_border() {
            (2u16, 2u16)
        } else {
            (0u16, 0u16)
        };
        let w = self
            .size_constraint
            .width
            .unwrap_or_else(|| stack_hint.min.width.saturating_add(border_extra_w));
        let h = self.size_constraint.height.unwrap_or_else(|| {
            stack_hint
                .min
                .height
                .saturating_add(self.band_height())
                .saturating_add(border_extra_h)
        });
        let size = ComponentSize::new(w.max(10), h.max(4));
        SizeHint {
            min: size,
            preferred: size,
            max: None,
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Render for TabbedPane<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme_binding.resolve(&ctx.theme);
        let fg = if self.focused {
            theme.fgbg_or_default(THEME_BORDER_FOCUS).fg
        } else {
            theme.fgbg_or_default(THEME_BORDER).fg
        };

        if let Some(tfb) = &self.tab_frame_border {
            tfb.clone_with_style(Style::default().fg(fg))
                .render(frame, area);
        } else {
            let resolved = self.border.clone().with_style(Style::default().fg(fg));
            if resolved.has_border() {
                let _ = resolved.render(frame, area);
            }
        }

        let inner = self.inner_area(area);
        if inner.width == 0 || inner.height == 0 {
            return;
        }

        let band_h = self.band_height();
        if inner.height > band_h {
            let band_area = Rect::new(inner.x, inner.y, inner.width, band_h);
            let stack_area = Rect::new(
                inner.x,
                inner.y + band_h,
                inner.width,
                inner.height - band_h,
            );
            self.tab_band.render_with_context(frame, band_area, ctx);
            self.stack.render_with_context(frame, stack_area, ctx);
            if self.tab_band.style == TabBandStyle::Raised {
                // Draw left │ at the tab row only when the leftmost tab is active,
                // giving the visual impression of the selected tab's left wall.
                let first_is_active =
                    self.tab_band.scroll_offset == 0 && self.tab_band.active_index == 0;
                if first_is_active {
                    let bt = self
                        .tab_frame_border
                        .as_ref()
                        .map(|t| t.border_type())
                        .unwrap_or(BorderType::Rounded);
                    let sty = Style::default().fg(fg);
                    // Tab row: draw left wall of the active tab
                    frame
                        .buffer_mut()
                        .set_string(area.x, area.y, bt.vertical_symbol(), sty);
                    // Separator row: overwrite ╭ with │ so the left wall is continuous
                    if area.height > 1 {
                        frame.buffer_mut().set_string(
                            area.x,
                            area.y + 1,
                            bt.vertical_symbol(),
                            sty,
                        );
                    }
                }
            }
            if self.tab_band.style == TabBandStyle::Raised {
                // For Raised: separator connects to the right border with ┤.
                self.patch_raised_right_junction(frame, inner, Style::default().fg(fg));
            } else {
                self.patch_separator_junctions(frame, inner);
            }
        } else {
            let band_area = Rect::new(inner.x, inner.y, inner.width, inner.height.min(band_h));
            self.tab_band.render_with_context(frame, band_area, ctx);
        }
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> HandleEvent for TabbedPane<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        let inner = self.inner_area(area);
        if inner.width == 0 || inner.height == 0 {
            return EventResult::Bubble;
        }
        let band_h = self.band_height();
        let band_area = Rect::new(inner.x, inner.y, inner.width, band_h.min(inner.height));

        let result = self.tab_band.handle_event(band_area, event, bus);
        if result.is_consumed() {
            return result;
        }

        if inner.height > band_h {
            let stack_area = Rect::new(
                inner.x,
                inner.y + band_h,
                inner.width,
                inner.height - band_h,
            );
            return self.stack.handle_event(stack_area, event, bus);
        }
        EventResult::Bubble
    }

    fn handle_action(&mut self, action: &UiAction) {
        if let UiAction::ComponentEvent {
            id,
            component: UiComponentType::TabBand,
            event: UiComponentEvent::Selected,
            payload,
        } = action
        {
            if id == &self.tabs_id
                && let Some(tab_id) = payload.item_id.as_ref()
            {
                self.stack.set_active_by_id(tab_id);
            }
        }
        self.tab_band.handle_action(action);
        self.stack.handle_action(action);
    }

    fn drain_actions(&mut self) -> Vec<UiAction> {
        let mut actions = self.tab_band.drain_actions();
        actions.extend(self.stack.drain_actions());
        actions
    }
}
