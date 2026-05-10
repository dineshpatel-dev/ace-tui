//! Convenience re-exports for consumers of `slick-tui`.
//!
//! Add `use slick_tui::prelude::*;` to a module and you get every commonly needed
//! component, layout, trait, theme constant, and system type in scope.

// --- Macros ------------------------------------------------------------------
pub use crate::{
    button, button_cancel, button_danger, button_delete, button_info, button_secondary, label,
    pane_border, pane_flex, select_box, select_box_enum,
};

// --- System ------------------------------------------------------------------
pub use crate::system::{
    AlternateHost, AppEventResult, AppRoot, EventBus, FocusRing, Id, InlineHost, ReplHost,
    ReplOutput, SharedUiLogger, SnapshotHost, ToastCorner, ToastManager, UiLogger,
};

// --- Traits ------------------------------------------------------------------
pub use crate::traits::{
    BoxSet, Click, Component, ComponentContext, ComponentSize, ComponentValue, ComponentVisuals,
    EventResult, Focusable, GetValue, HandleEvent, HorizontalGradient, Identified, Render,
    RenderBuffer, ScrollAxis, SetValue, SizeConstraint, SizeHint, SortOrder, TextProperty,
    ThemeBinding, ThemeBindingMode, ThemeOverrideSet, Themed, TitleProperty, ToastKind, UiAction,
    UiRawEvent, Variants, Widget, WidgetNode,
};

// --- Themes ------------------------------------------------------------------
pub use crate::themes::{
    FgBg,
    // Border
    THEME_BORDER,
    THEME_BORDER_FOCUS,
    THEME_BORDER_KIND,
    THEME_BORDER_RESIZE,
    THEME_BORDER_SHOW,
    THEME_BORDER_TYPE,
    // Colours / base
    THEME_DATAENTRY_BACKGROUND,
    THEME_ERROR,
    THEME_ERROR_FOCUS,
    THEME_FOCUS_MODIFIERS,
    THEME_INFO,
    THEME_INFO_FOCUS,
    THEME_LOADING_GLYPH,
    THEME_NORMAL,
    THEME_PANE_BORDER_TYPE,
    // Pane / titlebar
    THEME_PANE_STATUS,
    THEME_PANE_STATUS_FOCUS,
    THEME_PANE_STATUSBAR,
    THEME_PANE_STATUSBAR_FOCUS,
    THEME_PANE_TITLE,
    THEME_PANE_TITLE_FOCUS,
    THEME_PANE_TITLEBAR,
    THEME_PANE_TITLEBAR_FOCUS,
    THEME_PANE_TITLEBAR_FOCUS_GRADIENT_END,
    THEME_PANE_TITLEBAR_FOCUS_GRADIENT_START,
    THEME_PANE_TITLEBAR_GRADIENT_END,
    THEME_PANE_TITLEBAR_GRADIENT_START,
    THEME_PRIMARY,
    THEME_PRIMARY_FOCUS,
    // Scrollbar
    THEME_SCROLLBAR_COLORS,
    THEME_SCROLLBAR_COLORS_FOCUS,
    THEME_SCROLLBAR_CORNER,
    THEME_SCROLLBAR_HORIZONTAL_ARROW_LEFT,
    THEME_SCROLLBAR_HORIZONTAL_ARROW_RIGHT,
    THEME_SCROLLBAR_HORIZONTAL_THUMB,
    THEME_SCROLLBAR_HORIZONTAL_TRACKER,
    THEME_SCROLLBAR_VERTICAL_ARROW_DOWN,
    THEME_SCROLLBAR_VERTICAL_ARROW_UP,
    THEME_SCROLLBAR_VERTICAL_THUMB,
    THEME_SCROLLBAR_VERTICAL_TRACKER,
    THEME_SECONDARY,
    THEME_SECONDARY_FOCUS,
    // Select / dropdown
    THEME_SELECT_DROPDOWN_BORDER_KIND,
    // Split
    THEME_SPLIT_BAR,
    THEME_SPLIT_BAR_HOVER,
    THEME_SPLIT_MANAGED,
    // Table
    THEME_TABLE_FILTER_ACTIVE,
    THEME_TABLE_FILTER_INACTIVE,
    THEME_TABLE_SORT_ASC,
    THEME_TABLE_SORT_DESC,
    THEME_TABLE_SORT_NONE,
    // Toast
    THEME_TOAST_CLOSE_GLYPH,
    THEME_TOAST_DURATION_MS,
    THEME_TOAST_ERROR,
    THEME_TOAST_INFO,
    THEME_TOAST_SUCCESS,
    THEME_TOAST_WARNING,
    THEME_TOAST_WIDTH,
    // Tooltip
    THEME_TOOLTIP,
    THEME_TOOLTIP_BORDER,
    THEME_TOOLTIP_BORDER_TYPE,
    THEME_TOOLTIP_DELAY_MS,
    THEME_TOOLTIP_PADDING,
    THEME_WARNING,
    THEME_WARNING_FOCUS,
    // Window
    THEME_WINDOW_BACKGROUND,
    THEME_WINDOW_BACKGROUND_FOCUS,
    THEME_WINDOW_BORDER_TOP,
    THEME_WINDOW_TITLE,
    THEME_WINDOW_TITLE_FOCUS,
    THEME_WINDOW_TITLEBAR,
    THEME_WINDOW_TITLEBAR_FOCUS,
    Theme,
    ThemeScope,
    ThemeValue,
};

// --- Text --------------------------------------------------------------------
pub use crate::text::{char_screen_width, clip_to_width, screen_width, write_styled_line};

// --- Layouts -----------------------------------------------------------------
pub use crate::layouts::{
    BorderLayout, BorderRegion, BorderRowLayout, BorderRowRegion, FlexCross, FlexDirection,
    FlexJustify, FlexLayout, FlowLayout, GridCell, GridLayout, SplitDirection, SplitLayout,
};

// --- Components --------------------------------------------------------------
pub use crate::components::accordion::{Accordion, AccordionIconPosition, AccordionTitleAlignment};
pub use crate::components::border::{BorderPreset, BorderPropagation, BorderStyle, BorderType};
pub use crate::components::button::Button;
pub use crate::components::checkbox::CheckBox;
pub use crate::components::chip::Chip;
pub use crate::components::color_grid::ColorGrid;
pub use crate::components::drop_down_menu::{DropDownMenu, DropDownMenuItem, MenuOpenMode};
pub use crate::components::horizontal_line::{
    HorizontalLine, HorizontalLineStyle, HorizontalLineVerticalAlign,
};
pub use crate::components::input::Input;
pub use crate::components::label::Label;
pub use crate::components::list_view::{ListEntry, ListView, SelectionRender};
pub use crate::components::nav_menu::{NavMenu, NavMenuItem};
pub use crate::components::padding::Padding;
pub use crate::components::pane::Pane;
pub use crate::components::progress_bar::ProgressBar;
pub use crate::components::radio_group::{RadioGroup, RadioGroupLayout};
pub use crate::components::repl_pane::{ReplEntry, ReplPane};
pub use crate::components::scroll_pane::{
    ScrollActionKind, ScrollArrowHit, ScrollDragState, ScrollHitFlash, ScrollPaneState,
    ScrollThumbHit, ScrollTrackHit, ScrollbarRects, build_scroll_action, build_scroll_action_step,
    compute_scrollbar_rects, drag_scroll_to_offset, draw_scroll_pane, effective_scroll_pane_state,
    new_scroll_hit_flash, render_scroll_hit_flash, scroll_action_offset, scroll_arrow_hit,
    scroll_corner_hit, scroll_hit_cell, scroll_thumb_hit, scroll_track_hit, start_scroll_drag,
};
pub use crate::components::scroll_view::ScrollView;
pub use crate::components::select_box::{KeyValueItem, KeyValueModel, SelectBox, SelectWidthMode};
pub use crate::components::select_multiple::SelectMultiple;
pub use crate::components::slide_panel::SlidePanel;
pub use crate::components::split_pane::SplitPane;
pub use crate::components::stacked_pane::StackedPane;
pub use crate::components::tab_band::{TabBand, TabBandStyle, TabEntry};
pub use crate::components::tabbed_pane::{TabFrameBorder, TabbedPane};
pub use crate::components::table_view::{
    TableCell, TableColumn, TableColumnAlignment, TableRow, TableView,
};
pub use crate::components::toggle_switch::ToggleSwitch;
pub use crate::components::tree_view::{TreeNode, TreeView};
pub use crate::components::vertical_line::VerticalLine;
