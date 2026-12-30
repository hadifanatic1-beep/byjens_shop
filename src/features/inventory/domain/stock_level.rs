use chrono::{DateTime, Utc};

use super::{
    error::InventoryDomainError,
    value_objects::{InventoryItemId, WarehouseId},
};

/// Quantity state for one inventory item at one warehouse.
///
/// A missing row represents zero stock. Quantities are non-negative and
/// reserved stock cannot exceed on-hand stock. Mutating operations are
/// intentionally introduced in a later phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockLevel {
    inventory_item_id: InventoryItemId,
    warehouse_id: WarehouseId,
    on_hand_quantity: i64,
    reserved_quantity: i64,
    updated_at: DateTime<Utc>,
}

impl StockLevel {
    pub fn empty(
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        now: DateTime<Utc>,
    ) -> Self {
        Self {
            inventory_item_id,
            warehouse_id,
            on_hand_quantity: 0,
            reserved_quantity: 0,
            updated_at: now,
        }
    }

    pub fn reconstitute(
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        on_hand_quantity: i64,
        reserved_quantity: i64,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, InventoryDomainError> {
        if on_hand_quantity < 0 {
            return Err(InventoryDomainError::NegativeOnHandQuantity);
        }
        if reserved_quantity < 0 {
            return Err(InventoryDomainError::NegativeReservedQuantity);
        }
        if reserved_quantity > on_hand_quantity {
            return Err(InventoryDomainError::ReservedExceedsOnHand);
        }
        Ok(Self {
            inventory_item_id,
            warehouse_id,
            on_hand_quantity,
            reserved_quantity,
            updated_at,
        })
    }

    pub fn inventory_item_id(&self) -> InventoryItemId {

        self.inventory_item_id

    }
    pub fn warehouse_id(&self) -> WarehouseId {
        self.warehouse_id
    }
    pub fn on_hand_quantity(&self) -> i64 {
        self.on_hand_quantity
    }
    pub fn reserved_quantity(&self) -> i64 {
        self.reserved_quantity
    }
    pub fn available_quantity(&self) -> i64 {
        self.on_hand_quantity - self.reserved_quantity
    }
    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}
