use async_trait::async_trait;
use thiserror::Error;
use uuid::Uuid;

use crate::features::inventory::domain::{
    InventoryItemId, MovementReasonCode, MovementSource, StockLevel, StockMovement,
    StockMovementType, WarehouseId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementOperation {
    Receipt,
    Issue,
    Adjustment,
}

impl MovementOperation {
    pub const fn movement_type(self) -> StockMovementType {
        match self {
            Self::Receipt => StockMovementType::Receipt,
            Self::Issue => StockMovementType::Issue,
            Self::Adjustment => StockMovementType::Adjustment,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StockMovementDraft {
    pub inventory_item_id: InventoryItemId,
    pub warehouse_id: WarehouseId,
    pub operation: MovementOperation,
    pub quantity_delta: i64,
    pub reason_code: Option<MovementReasonCode>,
    pub idempotency_key: Uuid,
    pub source: Option<MovementSource>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockMovementResult {
    pub movement: StockMovement,
    pub stock_level: StockLevel,
    pub replayed: bool,
}

#[derive(Debug, Error)]
pub enum StockMovementRepositoryError {
    #[error("Inventory item not found")]
    InventoryItemNotFound,
    #[error("Inventory item is retired")]
    InventoryItemRetired,
    #[error("Warehouse not found")]
    WarehouseNotFound,
    #[error("Warehouse is inactive")]
    WarehouseInactive,
    #[error("Movement would reduce on-hand below reserved quantity")]
    InsufficientAvailableStock,
    #[error("Idempotency key was already used for a different command")]
    IdempotencyConflict,
    #[error("Movement data is invalid: {0}")]
    InvalidMovement(String),
    #[error("Stored Inventory movement data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Inventory movement storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait StockMovementRepository: Send + Sync {
    async fn record_movement(
        &self,
        draft: StockMovementDraft,
    ) -> Result<StockMovementResult, StockMovementRepositoryError>;
}
