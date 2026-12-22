use uuid::Uuid;

/// Identity of an `attribute` aggregate.
///
/// Defined in the shared kernel because `product` references attributes
/// by id; the `attribute` feature re-exports it from its domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttributeId(Uuid);

impl AttributeId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub const fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    pub const fn value(self) -> Uuid {
        self.0
    }
}

impl Default for AttributeId {
    fn default() -> Self {
        Self::new()
    }
}

/// Identity of an `attribute_option` entity.
///
/// Defined in the shared kernel because `product` references attribute
/// options by id; the `attribute` feature re-exports it from its domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttributeOptionId(Uuid);

impl AttributeOptionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub const fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    pub const fn value(self) -> Uuid {
        self.0
    }
}

impl Default for AttributeOptionId {
    fn default() -> Self {
        Self::new()
    }
}
