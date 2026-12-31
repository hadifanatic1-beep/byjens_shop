use async_trait::async_trait;
use thiserror::Error;

use crate::features::inventory::domain::{
    InventoryItem, InventoryItemId, StockLevel, Warehouse, WarehouseId,
};
use crate::integrations::sellable_item::{SellableItemLifecycleEvent, SellableItemReference};

#[derive(Debug, Error)]
pub enum InventoryRepositoryError {
    #[error("Warehouse code already exists")]
    DuplicateWarehouseCode,
    #[error("Sellable item is already registered in Inventory")]
    SellableItemAlreadyRegistered,
    #[error("Warehouse not found")]
    WarehouseNotFound,
    #[error("Inventory item not found")]
    InventoryItemNotFound,
    #[error("Inventory item has stock levels and cannot be unregistered")]
    InventoryItemHasStock,
    #[error("Stored inventory data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Inventory storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait InventoryRepository: Send + Sync {
    async fn insert_warehouse(
        &self,
        warehouse: Warehouse,
    ) -> Result<Warehouse, InventoryRepositoryError>;

    async fn find_warehouse(
        &self,
        id: WarehouseId,
    ) -> Result<Option<Warehouse>, InventoryRepositoryError>;

    async fn find_warehouse_by_code(
        &self,
        code: &str,
    ) -> Result<Option<Warehouse>, InventoryRepositoryError>;

    async fn update_warehouse(
        &self,
        warehouse: Warehouse,
    ) -> Result<Warehouse, InventoryRepositoryError>;

    async fn register_inventory_item(
        &self,
        item: InventoryItem,
    ) -> Result<InventoryItem, InventoryRepositoryError>;

    async fn find_inventory_item(
        &self,
        id: InventoryItemId,
    ) -> Result<Option<InventoryItem>, InventoryRepositoryError>;

    async fn find_inventory_item_by_sellable_item(
        &self,
        reference: SellableItemReference,
    ) -> Result<Option<InventoryItem>, InventoryRepositoryError>;

    /// Removes the Inventory registration for an external sellable identity.
    /// The operation is idempotent when no registration exists. Persistence
    /// must reject deletion while stock-level rows still reference the item.
    async fn unregister_inventory_item_by_sellable_item(
        &self,
        reference: SellableItemReference,
    ) -> Result<(), InventoryRepositoryError>;

    /// Atomically records the event in the inbox and applies its newer lifecycle revision.
    async fn apply_lifecycle_event(
        &self,
        event: SellableItemLifecycleEvent,
    ) -> Result<(), InventoryRepositoryError>;

    async fn find_stock_level(
        &self,
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
    ) -> Result<Option<StockLevel>, InventoryRepositoryError>;

    async fn list_stock_levels_for_item(
        &self,
        inventory_item_id: InventoryItemId,
    ) -> Result<Vec<StockLevel>, InventoryRepositoryError>;
}
