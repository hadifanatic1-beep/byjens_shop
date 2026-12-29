#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SellableItemStatus {
    Draft,
    Active,
    Archived,
}

impl SellableItemStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }

    pub const fn is_draft(self) -> bool {
        matches!(self, Self::Draft)
    }

    pub const fn is_active(self) -> bool {
        matches!(self, Self::Active)
    }

    pub const fn is_archived(self) -> bool {
        matches!(self, Self::Archived)
    }
}
