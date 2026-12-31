use std::sync::Arc;

use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::features::inventory::{
    application::ports::{
        ChangeStockReservation, CreateStockReservation, StockReservationCommandResult,
        StockReservationRepository, StockReservationRepositoryError,
    },
    domain::{InventoryItemId, ReservationReferenceType, StockReservationId, WarehouseId},
};

#[derive(Debug, Error)]
pub enum StockReservationCommandError {
    #[error("Reservation quantity must be greater than zero")]
    QuantityMustBePositive,
    #[error(transparent)]
    Repository(#[from] StockReservationRepositoryError),
}

#[derive(Debug, Clone)]
pub struct ReserveStockRequest {
    pub inventory_item_id: InventoryItemId,
    pub warehouse_id: WarehouseId,
    pub reference_type: ReservationReferenceType,
    pub reference_id: Uuid,
    pub quantity: i64,
    pub idempotency_key: Uuid,
    pub expires_at: Option<DateTime<Utc>>,
}

pub struct ReserveStock {
    repository: Arc<dyn StockReservationRepository>,
}

impl ReserveStock {
    pub fn new(repository: Arc<dyn StockReservationRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        request: ReserveStockRequest,
    ) -> Result<StockReservationCommandResult, StockReservationCommandError> {
        if request.quantity <= 0 {
            return Err(StockReservationCommandError::QuantityMustBePositive);
        }
        self.repository
            .create_reservation(CreateStockReservation {
                inventory_item_id: request.inventory_item_id,
                warehouse_id: request.warehouse_id,
                reference_type: request.reference_type,
                reference_id: request.reference_id,
                quantity: request.quantity,
                idempotency_key: request.idempotency_key,
                expires_at: request.expires_at,
            })
            .await
            .map_err(Into::into)
    }
}

#[derive(Debug, Clone)]
pub struct ReleaseStockRequest {
    pub reservation_id: StockReservationId,
    pub quantity: i64,
    pub idempotency_key: Uuid,
}

pub struct ReleaseStock {
    repository: Arc<dyn StockReservationRepository>,
}

impl ReleaseStock {
    pub fn new(repository: Arc<dyn StockReservationRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        request: ReleaseStockRequest,
    ) -> Result<StockReservationCommandResult, StockReservationCommandError> {
        if request.quantity <= 0 {
            return Err(StockReservationCommandError::QuantityMustBePositive);
        }
        self.repository
            .release_reservation(ChangeStockReservation {
                reservation_id: request.reservation_id,
                quantity: request.quantity,
                idempotency_key: request.idempotency_key,
            })
            .await
            .map_err(Into::into)
    }
}

#[derive(Debug, Clone)]
pub struct FulfillStockReservationRequest {
    pub reservation_id: StockReservationId,
    pub quantity: i64,
    pub idempotency_key: Uuid,
}

pub struct FulfillStockReservation {
    repository: Arc<dyn StockReservationRepository>,
}

impl FulfillStockReservation {
    pub fn new(repository: Arc<dyn StockReservationRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        request: FulfillStockReservationRequest,
    ) -> Result<StockReservationCommandResult, StockReservationCommandError> {
        if request.quantity <= 0 {
            return Err(StockReservationCommandError::QuantityMustBePositive);
        }
        self.repository
            .fulfill_reservation(ChangeStockReservation {
                reservation_id: request.reservation_id,
                quantity: request.quantity,
                idempotency_key: request.idempotency_key,
            })
            .await
            .map_err(Into::into)
    }
}
