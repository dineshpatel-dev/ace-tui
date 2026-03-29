#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum Id {
    Tag(String),
    Id(usize),
}

impl Id {
    pub fn tag(value: impl Into<String>) -> Self {
        Self::Tag(value.into())
    }

    pub fn tag_id(value: usize) -> Self {
        Self::Id(value)
    }

    pub fn with_suffix(&self, suffix: &str) -> Self {
        match self {
            Self::Tag(s) => Self::Tag(format!("{s}.{suffix}")),
            Self::Id(n) => Self::Tag(format!("{n}.{suffix}")),
        }
    }
}

impl From<&str> for Id {
    fn from(value: &str) -> Self {
        Self::tag(value)
    }
}

impl From<String> for Id {
    fn from(value: String) -> Self {
        Self::tag(value)
    }
}

impl From<usize> for Id {
    fn from(value: usize) -> Self {
        Self::tag_id(value)
    }
}

impl From<u32> for Id {
    fn from(value: u32) -> Self {
        Self::tag_id(value as usize)
    }
}
