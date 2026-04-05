use ratatui::layout::Rect;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Insets {
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
    pub left: u16,
}

impl Insets {
    pub fn new(top: u16, right: u16, bottom: u16, left: u16) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    pub fn all(value: u16) -> Self {
        Self::new(value, value, value, value)
    }

    pub fn horizontal(value: u16) -> Self {
        Self::new(0, value, 0, value)
    }

    pub fn width(&self) -> u16 {
        self.left.saturating_add(self.right)
    }

    pub fn height(&self) -> u16 {
        self.top.saturating_add(self.bottom)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Padding {
    pub margin: Insets,
    pub padding: Insets,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaddingPreset {
    None,
    Padding1,
    HorizontalPadding1,
}

impl Padding {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn none() -> Self {
        Self::default()
    }

    pub fn padding_1() -> Self {
        Self {
            margin: Insets::default(),
            padding: Insets::all(1),
        }
    }

    pub fn horizontal_padding_1() -> Self {
        Self {
            margin: Insets::default(),
            padding: Insets::horizontal(1),
        }
    }

    pub fn with_padding(mut self, padding: Insets) -> Self {
        self.padding = padding;
        self
    }

    /// Total horizontal space consumed by padding and margin combined.
    pub fn width_overhead(&self) -> u16 {
        self.padding.width().saturating_add(self.margin.width())
    }

    /// Total vertical space consumed by padding and margin combined.
    pub fn height_overhead(&self) -> u16 {
        self.padding.height().saturating_add(self.margin.height())
    }
}

impl From<PaddingPreset> for Padding {
    fn from(value: PaddingPreset) -> Self {
        match value {
            PaddingPreset::None => Self::none(),
            PaddingPreset::Padding1 => Self::padding_1(),
            PaddingPreset::HorizontalPadding1 => Self::horizontal_padding_1(),
        }
    }
}

pub fn inset_rect(rect: Rect, insets: Insets) -> Rect {
    let x = rect.x.saturating_add(insets.left);
    let y = rect.y.saturating_add(insets.top);
    let width = rect
        .width
        .saturating_sub(insets.left.saturating_add(insets.right));
    let height = rect
        .height
        .saturating_sub(insets.top.saturating_add(insets.bottom));
    Rect::new(x, y, width, height)
}
