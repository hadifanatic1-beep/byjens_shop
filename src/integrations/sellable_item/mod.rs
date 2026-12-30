//! Integration contract for referencing a Product-owned sellable identity.
//!
//! Inventory stores this opaque identity but does not import Product's
//! domain types or own the referenced entity. A composition-boundary adapter
//! translates Product's SellableItemId into this contract type.

use uuid::Uuid;

/// Opaque reference to a Product-owned sellable identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SellableItemReference(Uuid);

impl SellableItemReference {
    pub const fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }
    pub const fn value(self) -> Uuid {
        self.0
    }
}

impl From<Uuid> for SellableItemReference {
    fn from(value: Uuid) -> Self {
        Self::from_uuid(value)
    }
}
