use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::{
    features::inventory::domain::{
        InventoryItemId, MovementSourceType, StockMovement, StockMovementId, StockMovementType,
        WarehouseId,
    },
    shared::pagination::{PaginatedResult, Pagination},
};

#[derive(Debug, Clone)]
pub struct StockMovementHistoryFilter {
    pub inventory_item_id: InventoryItemId,
    pub warehouse_id: WarehouseId,
    pub movement_type: Option<StockMovementType>,
    pub recorded_from: Option<DateTime<Utc>>,
    pub recorded_to: Option<DateTime<Utc>>,
    pub source_type: Option<MovementSourceType>,
    pub source_id: Option<Uuid>,
    pub pagination: Pagination,
}

#[derive(Debug, Error)]
pub enum StockMovementReadRepositoryError {
    #[error("Inventory item not found")]
    InventoryItemNotFound,
    #[error("Warehouse not found")]
    WarehouseNotFound,
    #[error("Stock movement not found")]
    StockMovementNotFound,
    #[error("Stored Inventory movement data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Inventory movement read storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait StockMovementReadRepository: Send + Sync {
    async fn find_by_id(
        &self,
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        movement_id: StockMovementId,
    ) -> Result<StockMovement, StockMovementReadRepositoryError>;

    async fn list_history(
        &self,
        filter: StockMovementHistoryFilter,
    ) -> Result<PaginatedResult<StockMovement>, StockMovementReadRepositoryError>;
}
