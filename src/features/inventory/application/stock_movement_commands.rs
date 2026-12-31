use std::sync::Arc;

use thiserror::Error;
use uuid::Uuid;

use crate::features::inventory::{
    application::ports::{
        MovementOperation, StockMovementDraft, StockMovementRepository,
        StockMovementRepositoryError, StockMovementResult,
    },
    domain::{InventoryItemId, MovementReasonCode, MovementSource, WarehouseId},
};

#[derive(Debug, Error)]
pub enum StockMovementCommandError {
    #[error("Quantity must be greater than zero")]
    QuantityMustBePositive,
    #[error("Adjustment delta cannot be zero")]
    AdjustmentDeltaCannotBeZero,
    #[error(transparent)]
    Repository(#[from] StockMovementRepositoryError),
}

#[derive(Debug, Clone)]
pub struct ReceiveStockRequest {
    pub inventory_item_id: InventoryItemId,
    pub warehouse_id: WarehouseId,
    pub quantity: i64,
    pub reason_code: Option<MovementReasonCode>,
    pub idempotency_key: Uuid,
    pub source: Option<MovementSource>,
}

pub struct ReceiveStock {
    repository: Arc<dyn StockMovementRepository>,
}

impl ReceiveStock {
    pub fn new(repository: Arc<dyn StockMovementRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        request: ReceiveStockRequest,
    ) -> Result<StockMovementResult, StockMovementCommandError> {
        if request.quantity <= 0 {
            return Err(StockMovementCommandError::QuantityMustBePositive);
        }

        self.repository
            .record_movement(StockMovementDraft {
                inventory_item_id: request.inventory_item_id,
                warehouse_id: request.warehouse_id,
                operation: MovementOperation::Receipt,
                quantity_delta: request.quantity,
                reason_code: request.reason_code,
                idempotency_key: request.idempotency_key,
                source: request.source,
            })
            .await
            .map_err(Into::into)
    }
}

#[derive(Debug, Clone)]
pub struct IssueStockRequest {
    pub inventory_item_id: InventoryItemId,
    pub warehouse_id: WarehouseId,
    pub quantity: i64,
    pub reason_code: Option<MovementReasonCode>,
    pub idempotency_key: Uuid,
    pub source: Option<MovementSource>,
}

pub struct IssueStock {
    repository: Arc<dyn StockMovementRepository>,
}

impl IssueStock {
    pub fn new(repository: Arc<dyn StockMovementRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        request: IssueStockRequest,
    ) -> Result<StockMovementResult, StockMovementCommandError> {
        if request.quantity <= 0 {
            return Err(StockMovementCommandError::QuantityMustBePositive);
        }

        let quantity_delta = request
            .quantity
            .checked_neg()
            .ok_or(StockMovementCommandError::QuantityMustBePositive)?;

        self.repository
            .record_movement(StockMovementDraft {
                inventory_item_id: request.inventory_item_id,
                warehouse_id: request.warehouse_id,
                operation: MovementOperation::Issue,
                quantity_delta,
                reason_code: request.reason_code,
                idempotency_key: request.idempotency_key,
                source: request.source,
            })
            .await
            .map_err(Into::into)
    }
}

#[derive(Debug, Clone)]
pub struct AdjustStockRequest {
    pub inventory_item_id: InventoryItemId,
    pub warehouse_id: WarehouseId,
    pub quantity_delta: i64,
    pub reason_code: MovementReasonCode,
    pub idempotency_key: Uuid,
    pub source: Option<MovementSource>,
}

pub struct AdjustStock {
    repository: Arc<dyn StockMovementRepository>,
}

impl AdjustStock {
    pub fn new(repository: Arc<dyn StockMovementRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        request: AdjustStockRequest,
    ) -> Result<StockMovementResult, StockMovementCommandError> {
        if request.quantity_delta == 0 {
            return Err(StockMovementCommandError::AdjustmentDeltaCannotBeZero);
        }

        self.repository
            .record_movement(StockMovementDraft {
                inventory_item_id: request.inventory_item_id,
                warehouse_id: request.warehouse_id,
                operation: MovementOperation::Adjustment,
                quantity_delta: request.quantity_delta,
                reason_code: Some(request.reason_code),
                idempotency_key: request.idempotency_key,
                source: request.source,
            })
            .await
            .map_err(Into::into)
    }
}
