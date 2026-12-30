use chrono::{DateTime, Utc};

use crate::integrations::sellable_item::SellableItemReference;

use super::value_objects::InventoryItemId;

/// Inventory's record for a Product-owned sellable identity.
///
/// One inventory item may have stock in many warehouses. The external
/// reference is opaque: Inventory neither imports Product's domain nor
/// owns the referenced sellable identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryItem {
    id: InventoryItemId,
    sellable_item: SellableItemReference,
    created_at: DateTime<Utc>,
}

impl InventoryItem {
    pub fn create(
        id: InventoryItemId,
        sellable_item: SellableItemReference,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            sellable_item,
            created_at,
        }
    }

    pub fn reconstitute(
        id: InventoryItemId,
        sellable_item: SellableItemReference,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self::create(id, sellable_item, created_at)
    }

    pub fn id(&self) -> InventoryItemId {

        self.id

    }
    pub fn sellable_item(&self) -> SellableItemReference {
        self.sellable_item
    }
    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}
