use chrono::{DateTime, Utc};

use super::{
    error::InventoryDomainError,
    value_objects::{InventoryItemId, WarehouseId},
};

/// Current quantity projection for one inventory item at one warehouse.
/// The movement ledger is the audit history; this aggregate is the fast read model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockLevel {
    inventory_item_id: InventoryItemId,
    warehouse_id: WarehouseId,
    on_hand_quantity: i64,
    reserved_quantity: i64,
    last_movement_sequence: i64,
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
            last_movement_sequence: 0,
            updated_at: now,
        }
    }

    pub fn reconstitute(
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        on_hand_quantity: i64,
        reserved_quantity: i64,
        last_movement_sequence: i64,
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
        if last_movement_sequence < 0 {
            return Err(InventoryDomainError::NegativeLastMovementSequence);
        }
        if last_movement_sequence == 0 && on_hand_quantity != 0 {
            return Err(InventoryDomainError::StockLevelWithoutMovementHistory);
        }
        Ok(Self {
            inventory_item_id,
            warehouse_id,
            on_hand_quantity,
            reserved_quantity,
            last_movement_sequence,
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
    pub fn last_movement_sequence(&self) -> i64 {
        self.last_movement_sequence
    }
    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}
