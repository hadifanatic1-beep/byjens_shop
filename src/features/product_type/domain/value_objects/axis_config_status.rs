/// Lifecycle of an axis configuration version. A `Draft` is
/// editable; once `Sealed` the version — and its axis rows — are
/// immutable forever.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AxisConfigStatus {
    Draft,
    Sealed,
}

impl AxisConfigStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Sealed => "sealed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "sealed" => Some(Self::Sealed),
            _ => None,
        }
    }

    pub const fn is_sealed(self) -> bool {
        matches!(self, Self::Sealed)
    }
}
