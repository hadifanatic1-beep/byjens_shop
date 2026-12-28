use std::fmt::{Display, Formatter, Result};

use uuid::Uuid;

#[derive(Debug, Hash, PartialEq, Eq, Clone, Copy)]
pub struct ProductVariantId(Uuid);

impl ProductVariantId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    pub fn value(self) -> Uuid {
        self.0
    }
}

impl Default for ProductVariantId {
    fn default() -> Self {
        Self::new()
    }
}

impl Display for ProductVariantId {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        write!(f, "{}", self.0)
    }
}
