use uuid::Uuid;

/// Identity of an axis configuration version owned by a product
/// type. Lives in the product_type domain because only that feature
/// references versions today; a future feature binding products to a
/// version will consume it through a read port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AxisConfigVersionId(Uuid);

impl AxisConfigVersionId {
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

impl Default for AxisConfigVersionId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for AxisConfigVersionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
