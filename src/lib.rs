pub mod components;
pub mod layouts;
pub mod prelude;
pub mod system;
pub mod text;
pub mod themes;
pub mod traits;
pub mod widget;

/// Shorthand for creating a [`components::label::Label`] with an id and text.
///
/// ```rust
/// let lbl = label!(MyId::Title, "Hello");
/// // equivalent to: Label::new(MyId::Title).with_text("Hello")
/// ```
#[macro_export]
macro_rules! label {
    ($id:expr, $text:expr) => {
        $crate::components::label::Label::new($id).with_text($text)
    };
}

/// Shorthand for creating a [`components::button::Button`] with an id and text.
///
/// ```rust
/// let btn = button!(MyId::Save, "Save");
/// // equivalent to: Button::new(MyId::Save).with_text("Save")
/// ```
#[macro_export]
macro_rules! button {
    ($id:expr, $text:expr) => {
        $crate::components::button::Button::new($id).with_text($text)
    };
}

/// Shorthand for creating a [`components::button::Button`] with the
/// [`components::button::ButtonPreset::Danger`] preset.
///
/// ```rust
/// let btn = button_danger!(MyId::Delete, "Delete");
/// // equivalent to: button!(MyId::Delete, "Delete").with_preset(ButtonPreset::Danger)
/// ```
#[macro_export]
macro_rules! button_danger {
    ($id:expr, $text:expr) => {
        $crate::button!($id, $text).with_preset($crate::components::button::ButtonPreset::Danger)
    };
}

#[macro_export]
macro_rules! button_info {
    ($id:expr, $text:expr) => {
        $crate::button!($id, $text).with_preset($crate::components::button::ButtonPreset::Info)
    };
}

#[macro_export]
macro_rules! button_secondary {
    ($id:expr, $text:expr) => {
        $crate::button!($id, $text).with_preset($crate::components::button::ButtonPreset::Secondary)
    };
}

#[macro_export]
macro_rules! button_cancel {
    ($id:expr, $text:expr) => {
        $crate::button!($id, $text).with_preset($crate::components::button::ButtonPreset::Secondary)
    };
}

#[macro_export]
macro_rules! button_delete {
    ($id:expr, $text:expr) => {
        $crate::button!($id, $text).with_preset($crate::components::button::ButtonPreset::Danger)
    };
}

/// Shorthand for creating a [`components::pane::Pane`] with a horizontal-start
/// [`layouts::FlexLayout`] and a list of child components.
///
/// ```rust
/// let row = pane_flex!(MyId::Header, label!(MyId::Title, "Doctor"), button!(MyId::Exit, "Exit"));
/// ```
#[macro_export]
macro_rules! pane_flex {
    ($id:expr $(, $component:expr )* $(,)?) => {{
        let pane = $crate::components::pane::Pane::new($id)
            .with_layout($crate::layouts::FlexLayout::horizontal_start());
        $(let pane = pane.add($component);)*
        pane
    }};
}

/// Shorthand for creating a [`components::pane::Pane`] with a
/// [`layouts::BorderLayout`] and any subset of named regions.
///
/// Supported region names:
/// - `top` / `north`
/// - `bottom` / `south`
/// - `left` / `west`
/// - `right` / `east`
/// - `center`
///
/// Region entries may appear in any order.
///
/// ```rust
/// let pane = pane_border!(
///     MyId::Header,
///     left => label!(MyId::Title, "Doctor"),
///     right => button!(MyId::Exit, "Exit"),
///     bottom => HorizontalLine::new(MyId::Rule),
/// );
/// ```
#[macro_export]
macro_rules! pane_border {
    ($id:expr $(, $region:ident => $component:expr )* $(,)?) => {{
        let layout = $crate::layouts::BorderLayout::default();
        $(let layout = $crate::pane_border!(@region layout, $region, $component);)*
        $crate::components::pane::Pane::new($id).with_layout(layout)
    }};

    (@region $layout:ident, top, $component:expr) => {
        $layout.add_top($component)
    };
    (@region $layout:ident, north, $component:expr) => {
        $layout.add_north($component)
    };
    (@region $layout:ident, bottom, $component:expr) => {
        $layout.add_bottom($component)
    };
    (@region $layout:ident, south, $component:expr) => {
        $layout.add_south($component)
    };
    (@region $layout:ident, left, $component:expr) => {
        $layout.add_left($component)
    };
    (@region $layout:ident, west, $component:expr) => {
        $layout.add_west($component)
    };
    (@region $layout:ident, right, $component:expr) => {
        $layout.add_right($component)
    };
    (@region $layout:ident, east, $component:expr) => {
        $layout.add_east($component)
    };
    (@region $layout:ident, center, $component:expr) => {
        $layout.add_center($component)
    };
}

/// Shorthand for creating a [`components::select_box::SelectBox`] with explicit key/value pairs.
///
/// ```rust
/// let s = select_box!(MyId::Sel, Environment::Local, "Local", Environment::Staging, "Staging");
/// ```
#[macro_export]
macro_rules! select_box {
    ($id:expr, $( $key:expr, $value:expr ),* $(,)?) => {
        $crate::components::select_box::SelectBox::new(
            $id,
            $crate::components::select_box::KeyValueModel::new(vec![
                $( $crate::components::select_box::KeyValueItem::new($key, $value) ),*
            ])
        )
        .with_no_border()
    };
}

/// Shorthand for creating a [`components::select_box::SelectBox`] from all variants of an enum.
/// The enum must implement [`traits::Variants`], [`std::fmt::Display`], and [`Into<String>`].
/// Each item's key and display value both come from the enum's `Display` impl.
///
/// ```rust
/// let s = select_box_enum!(MyId::Sel, Environment);
/// ```
#[macro_export]
macro_rules! select_box_enum {
    ($id:expr, $enum:ty) => {{
        let items = <$enum as $crate::traits::Variants>::variants()
            .iter()
            .map(|v| $crate::components::select_box::KeyValueItem::new(v.clone(), v.to_string()))
            .collect::<Vec<_>>();
        $crate::components::select_box::SelectBox::new(
            $id,
            $crate::components::select_box::KeyValueModel::new(items),
        )
        .with_no_border()
    }};
}
