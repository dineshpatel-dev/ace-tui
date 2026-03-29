use std::hash::Hash;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::buffer::Buffer;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;

use crate::components::border::{BorderPropagation, BorderStyle, BorderType, ControlChrome};
use crate::components::padding::{inset_rect, Padding};
use crate::system::{EventBus, Id as CoreId, TooltipBehavior, TooltipTarget};
use crate::themes::{
    Theme, THEME_BORDER, THEME_BORDER_FOCUS,
    THEME_FOCUS_MODIFIERS, THEME_BORDER_TYPE,
};
use crate::traits::{
    Click, Component, ComponentContext, ComponentSize, EventResult, Focusable, HandleEvent,
    Identified, Render, RenderBuffer, SizeConstraint, ThemeBinding, Themed, UiAction, UiRawEvent,
};

#[derive(Clone, Debug)]
pub struct ButtonState {
    // properties
    pub text: String,

    // misc
    pub shortcut: Option<KeyCode>,
    pub mnemonic: Option<char>,
    pub mnemonic_index: Option<usize>,

    // Styles
    pub text_style: Style,
    pub background_style: Style,

    pub disabled_text_style: Style,
    pub disabled_background_style: Style,

    // Alignment and Padding
    pub alignment: Alignment,
    pub padding: Padding,
    pub focus_modifiers: Modifier,
}

impl ButtonState {
    fn new() -> Self {
        ButtonState {
            text: String::new(),
            shortcut: None,
            mnemonic: None,
            mnemonic_index: None,
            text_style: Style::default().fg(Color::Black).bg(Color::White),
            background_style: Style::default().bg(Color::White),
            disabled_text_style: Style::default().fg(Color::DarkGray).bg(Color::Gray),
            disabled_background_style: Style::default().bg(Color::Gray),
            alignment: Alignment::Center,
            padding: Padding::default(),
            focus_modifiers: Modifier::UNDERLINED,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonPreset {
    Default,
    Success,
    Secondary,
    Danger,
    Info,
    Warning,
    Disabled,
}

#[derive(Clone, Copy, Debug, Default)]
struct ButtonStyleOverrides {
    text_style: bool,
    background_style: bool,
    disabled_text_style: bool,
    disabled_background_style: bool,
    focus_modifiers: bool,
    padding: bool,
}

#[derive(Clone, Debug)]
pub struct Button<Id: Clone + Eq + Hash + 'static> {
    id: Id,
    state: ButtonState,
    chrome: ControlChrome<Id>,
    size_constraint: SizeConstraint,
    focused: bool,
    hovered: bool,
    disabled: bool,
    theme_binding: ThemeBinding,
    preset: Option<ButtonPreset>,
    style_overrides: ButtonStyleOverrides,
    pending_actions: Vec<UiAction>,
    tooltip: TooltipBehavior,
}

impl<Id: Clone + Eq + Hash + 'static> Button<Id> {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            state: ButtonState::new(),
            chrome: ControlChrome::from_style(BorderStyle::new())
                .with_theme_prefix("system.button.border"),
            size_constraint: SizeConstraint::default(),
            focused: false,
            hovered: false,
            disabled: false,
            theme_binding: ThemeBinding::default(),
            preset: None,
            style_overrides: ButtonStyleOverrides::default(),
            pending_actions: Vec::new(),
            tooltip: TooltipBehavior::default(),
        }
    }

    pub fn default_preset(id: Id) -> Self {
        Self::new(id).with_preset(ButtonPreset::Default)
    }

    pub fn success(id: Id) -> Self {
        Self::new(id).with_preset(ButtonPreset::Success)
    }

    pub fn secondary(id: Id) -> Self {
        Self::new(id).with_preset(ButtonPreset::Secondary)
    }

    pub fn danger(id: Id) -> Self {
        Self::new(id).with_preset(ButtonPreset::Danger)
    }

    pub fn info(id: Id) -> Self {
        Self::new(id).with_preset(ButtonPreset::Info)
    }

    pub fn warning(id: Id) -> Self {
        Self::new(id).with_preset(ButtonPreset::Warning)
    }

    pub fn disabled(id: Id) -> Self {
        Self::new(id).with_preset(ButtonPreset::Disabled)
    }

    pub fn with_theme(mut self, theme: Theme) -> Self {
        self.theme_binding.set_merged_theme(theme.clone());
        self.apply_theme_to_self(&theme);
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        let (text, mnemonic, mnemonic_index) = parse_button_text(&text.into());
        self.state.text = text;
        self.state.mnemonic = mnemonic;
        self.state.mnemonic_index = mnemonic_index;
        self
    }

    pub fn with_shortcut(mut self, shortcut: KeyCode) -> Self {
        self.state.shortcut = Some(shortcut);
        self
    }

    pub fn with_mnemonic(mut self, mnemonic: char) -> Self {
        self.state.mnemonic = Some(mnemonic);
        self.state.mnemonic_index = self
            .state
            .text
            .chars()
            .position(|ch| ch.eq_ignore_ascii_case(&mnemonic));
        self
    }

    pub fn with_focus_modifiers(mut self, modifiers: Modifier) -> Self {
        self.state.focus_modifiers = modifiers;
        self.style_overrides.focus_modifiers = true;
        self
    }

    pub fn with_text_style(mut self, text_style: Style) -> Self {
        self.state.text_style = text_style;
        self.style_overrides.text_style = true;
        self
    }

    pub fn with_text_color(mut self, color: Color) -> Self {
        self.state.text_style = self.state.text_style.fg(color);
        self.style_overrides.text_style = true;
        self
    }

    pub fn with_disabled_text_style(mut self, text_style: Style) -> Self {
        self.state.disabled_text_style = text_style;
        self.style_overrides.disabled_text_style = true;
        self
    }

    pub fn with_disabled_text_color(mut self, color: Color) -> Self {
        self.state.disabled_text_style = self.state.disabled_text_style.fg(color);
        self.style_overrides.disabled_text_style = true;
        self
    }

    pub fn with_background_style(mut self, background_style: Style) -> Self {
        self.state.background_style = background_style;
        self.style_overrides.background_style = true;
        self
    }

    pub fn with_background_color(mut self, color: Color) -> Self {
        self.state.background_style = self.state.background_style.bg(color);
        self.state.text_style = self.state.text_style.bg(color);
        self.style_overrides.background_style = true;
        self.style_overrides.text_style = true;
        self
    }

    pub fn with_disabled_background_style(mut self, background_style: Style) -> Self {
        self.state.disabled_background_style = background_style;
        self.style_overrides.disabled_background_style = true;
        self
    }

    pub fn with_disabled_background_color(mut self, color: Color) -> Self {
        self.state.disabled_background_style = self.state.disabled_background_style.bg(color);
        self.state.disabled_text_style = self.state.disabled_text_style.bg(color);
        self.style_overrides.disabled_background_style = true;
        self.style_overrides.disabled_text_style = true;
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn with_tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = self.tooltip.with_text(text);
        self
    }

    pub fn with_tooltip_delay_ms(mut self, delay_ms: u16) -> Self {
        self.tooltip = self.tooltip.with_delay_ms(delay_ms);
        self
    }

    pub fn with_preset(mut self, preset: ButtonPreset) -> Self {
        self.preset = Some(preset);
        if preset == ButtonPreset::Disabled {
            self.disabled = true;
        }
        self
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

    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.state.padding = padding;
        self.style_overrides.padding = true;
        self
    }

    pub fn with_alignment(mut self, alignment: Alignment) -> Self {
        self.state.alignment = alignment;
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

    pub fn text(&self) -> &str {
        &self.state.text
    }

    pub fn shortcut(&self) -> Option<KeyCode> {
        self.state.shortcut
    }

    pub fn mnemonic(&self) -> Option<char> {
        self.state.mnemonic
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    pub fn tooltip_at(&self, area: Rect, column: u16, row: u16) -> Option<TooltipTarget<Id>> {
        self.tooltip.target_at(self.id.clone(), area, column, row)
    }
}

impl<Id: Clone + Eq + Hash + Default + 'static> Default for Button<Id> {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

impl<Id: Clone + Eq + Hash + 'static> Identified<Id> for Button<Id> {
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> Click for Button<Id> {
    fn click(&mut self) {}
}

impl<Id: Clone + Eq + Hash + 'static> Focusable for Button<Id> {
    fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    fn can_focus(&self) -> bool {
        !self.disabled
    }
}

impl<Id: Clone + Eq + Hash + 'static> Themed for Button<Id> {
    fn apply_theme(&mut self, theme: Theme) {
        if !self.theme_binding.has_override() {
            self.apply_theme_to_self(&theme);
        }
    }

    fn has_theme_override(&self) -> bool {
        self.theme_binding.has_override()
    }
}

impl<Id: Clone + Eq + Hash + Into<CoreId> + 'static> HandleEvent for Button<Id> {
    fn handle_event(&mut self, area: Rect, event: UiRawEvent, bus: &mut EventBus) -> EventResult {
        if self.disabled {
            return EventResult::Bubble;
        }

        match event {
            UiRawEvent::Activate => {
                if self.focused {
                    bus.publish(UiAction::ButtonPressed {
                        id: self.id.clone().into(),
                        text: self.state.text.clone(),
                    });
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::KeyPress(key) => {
                if !self.focused {
                    return EventResult::Bubble;
                }
                match key.code {
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        bus.publish(UiAction::ButtonPressed {
                            id: self.id.clone().into(),
                            text: self.state.text.clone(),
                        });
                        EventResult::Handled
                    }
                    _ => EventResult::Bubble,
                }
            }
            UiRawEvent::MouseDown { column, row } => {
                let outer = inset_rect(area, self.state.padding.margin);
                let Some(content_area) = self.chrome.border().content_area(outer, self.chrome.visual()) else {
                    return EventResult::Bubble;
                };
                let inner = inset_rect(content_area, self.state.padding.padding);
                if point_in_rect(column, row, inner) {
                    bus.publish(UiAction::ButtonPressed {
                        id: self.id.clone().into(),
                        text: self.state.text.clone(),
                    });
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            UiRawEvent::MouseMove { column, row } => {
                self.hovered = point_in_rect(column, row, area);
                if self.hovered {
                    EventResult::Handled
                } else {
                    EventResult::Bubble
                }
            }
            _ => EventResult::Bubble,
        }
    }
    fn handle_hotkey(&mut self, key: KeyEvent, bus: &mut EventBus) -> EventResult {
        if self.disabled {
            return EventResult::Bubble;
        }

        if self.state.shortcut == Some(key.code) {
            bus.publish(UiAction::ButtonPressed {
                id: self.id.clone().into(),
                text: self.state.text.clone(),
            });
            return EventResult::Handled;
        }

        if let (KeyCode::Char(ch), Some(mnemonic)) = (key.code, self.state.mnemonic)
            && ch.eq_ignore_ascii_case(&mnemonic)
            && key.modifiers.contains(KeyModifiers::ALT)
            && !key.modifiers.contains(KeyModifiers::CONTROL)
        {
            bus.publish(UiAction::ButtonPressed {
                id: self.id.clone().into(),
                text: self.state.text.clone(),
            });
            return EventResult::Handled;
        }

        EventResult::Bubble
    }

    fn drain_actions(&mut self) -> Vec<UiAction> {
        std::mem::take(&mut self.pending_actions)
    }
}

impl<Id: Clone + Eq + Hash + 'static> Render for Button<Id> {
    fn render_with_context(&self, frame: &mut Frame<'_>, area: Rect, ctx: &ComponentContext) {
        self.render_buffer_with_context(area, frame.buffer_mut(), ctx);
    }
}

impl<Id: Clone + Eq + Hash + 'static> RenderBuffer for Button<Id> {
    fn render_buffer_with_context(&self, area: Rect, buf: &mut Buffer, ctx: &ComponentContext) {
        let mut resolved = self.clone();
        let resolved_theme = resolved.theme_binding.resolve(&ctx.theme);
        resolved.apply_theme_to_self(&resolved_theme);
        if let Some(preset) = resolved.preset {
            resolved.apply_preset_to_self(preset, &resolved_theme);
        }

        let outer = inset_rect(area, resolved.state.padding.margin);
        if outer.width == 0 || outer.height == 0 {
            return;
        }

        let border = if (resolved.focused || resolved.hovered) && !resolved.disabled {
            resolved.chrome.resolved_visual(&resolved_theme, true, true)
        } else {
            resolved
                .chrome
                .resolved_visual(&resolved_theme, resolved.focused, resolved.hovered)
        };

        let Some(content_area) = border.render_buffer(buf, outer) else {
            return;
        };

        let fill_style = if resolved.disabled {
            resolved.state.disabled_background_style
        } else if resolved.focused {
            focus_fill_style(
                resolved.state.background_style,
                &resolved_theme,
                resolved.preset,
            )
        } else {
            resolved.state.background_style
        };
        Paragraph::new("").style(fill_style).render(content_area, buf);

        let inner = inset_rect(content_area, resolved.state.padding.padding);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        let text_area = Rect::new(
            inner.x,
            inner.y.saturating_add(inner.height.saturating_sub(1) / 2),
            inner.width,
            1,
        );

        let text_style = if resolved.disabled {
            resolved.state.disabled_text_style
        } else if resolved.focused {
            focus_text_style(resolved.state.text_style, &resolved_theme, resolved.preset)
        } else {
            resolved.state.text_style
        };
        let text_style = if resolved.focused && !resolved.disabled {
            text_style.add_modifier(resolved.state.focus_modifiers)
        } else if resolved.hovered && !resolved.disabled {
            text_style.add_modifier(Modifier::BOLD)
        } else {
            text_style
        };
        Paragraph::new(button_line(
            &resolved.state.text,
            resolved.state.mnemonic_index,
            text_style,
        ))
        .alignment(resolved.state.alignment)
        .render(text_area, buf);
    }
}

impl<Id: Clone + Eq + Hash + 'static> Component for Button<Id> {
fn size_hint(&self) -> crate::traits::SizeHint {
        crate::traits::SizeHint::fixed({
        let theme = self.theme_binding.resolve(&Theme::default());
        let border = self
            .chrome
            .visual()
            .clone()
            .with_theme_keys(&theme, &["system.button.border.type", THEME_BORDER_TYPE]);
        let padding = if self.style_overrides.padding {
            self.state.padding
        } else {
            theme.padding_or_default("system.button.default.padding")
        };
        let content_width = self
            .state
            .text
            .chars()
            .count()
            .min(u16::MAX as usize) as u16;
        let mut width = content_width
            .saturating_add(padding.padding.left)
            .saturating_add(padding.padding.right)
            .saturating_add(padding.margin.left)
            .saturating_add(padding.margin.right);
        let mut height = 1u16
            .saturating_add(padding.padding.top)
            .saturating_add(padding.padding.bottom)
            .saturating_add(padding.margin.top)
            .saturating_add(padding.margin.bottom);

        if border.has_border() {
            width = width.saturating_add(2);
            height = height.saturating_add(2);
        }

        self.size_constraint
            .apply_to(ComponentSize::new(width.max(1), height.max(1)))
    
        })
    }}

impl<Id: Clone + Eq + Hash + 'static> Button<Id> {
    fn apply_theme_to_self(&mut self, theme: &Theme) {
        self.chrome.set_visual(
            self.chrome
                .visual()
                .clone()
                .with_style(Style::default().fg(theme.fgbg_or_default(THEME_BORDER).fg))
                .with_theme_keys(theme, &["system.button.border.type", THEME_BORDER_TYPE]),
        );
        self.chrome.set_focused_border_style(
            Style::default().fg(theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
        );
        self.chrome.set_hovered_border_style(
            Style::default().fg(theme.fgbg_or_default(THEME_BORDER_FOCUS).fg),
        );
        if self.preset.is_none() {
            if !self.style_overrides.text_style {
                let value = theme.fgbg_or_default("system.button.default");
                self.state.text_style = Style::default()
                    .fg(value.fg)
                    .bg(value.bg);
            }
            if !self.style_overrides.background_style {
                self.state.background_style =
                    Style::default().bg(theme.fgbg_or_default("system.button.default").bg);
            }
            if !self.style_overrides.disabled_text_style {
                let value = theme.fgbg_or_default("system.button.disabled");
                self.state.disabled_text_style = Style::default()
                    .fg(value.fg)
                    .bg(value.bg);
            }
            if !self.style_overrides.disabled_background_style {
                self.state.disabled_background_style =
                    Style::default().bg(theme.fgbg_or_default("system.button.disabled").bg);
            }
        }
        if !self.style_overrides.padding {
            self.state.padding = theme.padding_or_default("system.button.default.padding");
        }
        if !self.style_overrides.focus_modifiers {
            self.state.focus_modifiers = theme.modifier_or_default(THEME_FOCUS_MODIFIERS);
        }
    }

    fn apply_preset_to_self(&mut self, preset: ButtonPreset, theme: &Theme) {
        let palette = theme.fgbg_or_default(color_key_for_preset(preset));
        if !self.style_overrides.text_style {
            self.state.text_style = Style::default().fg(palette.fg).bg(palette.bg);
        }
        if !self.style_overrides.background_style {
            self.state.background_style = Style::default().bg(palette.bg);
        }
        if !self.style_overrides.disabled_text_style {
            let disabled = theme.fgbg_or_default("system.button.disabled");
            self.state.disabled_text_style = Style::default().fg(disabled.fg).bg(disabled.bg);
        }
        if !self.style_overrides.disabled_background_style {
            self.state.disabled_background_style =
                Style::default().bg(theme.fgbg_or_default("system.button.disabled").bg);
        }
    }
}

fn color_key_for_preset(preset: ButtonPreset) -> &'static str {
    match preset {
        ButtonPreset::Default => "system.button.default",
        ButtonPreset::Success => "system.button.success",
        ButtonPreset::Secondary => "system.button.secondary",
        ButtonPreset::Danger => "system.button.danger",
        ButtonPreset::Info => "system.button.info",
        ButtonPreset::Warning => "system.button.warning",
        ButtonPreset::Disabled => "system.button.disabled",
    }
}

fn focus_key_for_preset(preset: ButtonPreset) -> &'static str {
    match preset {
        ButtonPreset::Default => "system.button.focus",
        ButtonPreset::Success => "system.button.success.focus",
        ButtonPreset::Secondary => "system.button.secondary.focus",
        ButtonPreset::Danger => "system.button.danger.focus",
        ButtonPreset::Info => "system.button.info.focus",
        ButtonPreset::Warning => "system.button.warning.focus",
        ButtonPreset::Disabled => "system.button.disabled.focus",
    }
}

fn focus_fill_style(style: Style, theme: &Theme, preset: Option<ButtonPreset>) -> Style {
    let value = theme.fgbg_or_default(focus_key_for_preset(preset.unwrap_or(ButtonPreset::Default)));
    style.bg(value.bg)
}

fn focus_text_style(style: Style, theme: &Theme, preset: Option<ButtonPreset>) -> Style {
    let value = theme.fgbg_or_default(focus_key_for_preset(preset.unwrap_or(ButtonPreset::Default)));
    style.fg(value.fg).bg(value.bg)
}

fn point_in_rect(column: u16, row: u16, area: Rect) -> bool {
    column >= area.x
        && column < area.x.saturating_add(area.width)
        && row >= area.y
        && row < area.y.saturating_add(area.height)
}

fn button_line(text: &str, mnemonic_index: Option<usize>, style: Style) -> Line<'static> {
    let Some(mnemonic_index) = mnemonic_index else {
        return Line::from(Span::styled(text.to_string(), style));
    };

    let mut spans = Vec::new();
    for (index, ch) in text.chars().enumerate() {
        let mut ch_style = style;
        if index == mnemonic_index {
            ch_style = ch_style.add_modifier(Modifier::UNDERLINED);
        }
        spans.push(Span::styled(ch.to_string(), ch_style));
    }
    Line::from(spans)
}

fn parse_button_text(text: &str) -> (String, Option<char>, Option<usize>) {
    let mut parsed = String::with_capacity(text.len());
    let mut mnemonic = None;
    let mut mnemonic_index = None;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch != '&' {
            parsed.push(ch);
            continue;
        }

        match chars.peek().copied() {
            Some('&') => {
                parsed.push('&');
                chars.next();
            }
            Some(next) if mnemonic.is_none() => {
                mnemonic = Some(next);
                mnemonic_index = Some(parsed.chars().count());
            }
            Some(_) => {}
            None => parsed.push('&'),
        }
    }

    if mnemonic_index.is_none() && mnemonic.is_some() {
        mnemonic_index = parsed
            .chars()
            .position(|ch| mnemonic.is_some_and(|needle| ch.eq_ignore_ascii_case(&needle)));
    }

    (parsed, mnemonic, mnemonic_index)
}
