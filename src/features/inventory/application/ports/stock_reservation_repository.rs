use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::features::inventory::domain::{
    InventoryItemId, ReservationReferenceType, StockLevel, StockMovement, StockReservation,
    StockReservationId, WarehouseId,
};

#[derive(Debug, Clone)]
pub struct CreateStockReservation {
    pub inventory_item_id: InventoryItemId,
    pub warehouse_id: WarehouseId,
    pub reference_type: ReservationReferenceType,
    pub reference_id: Uuid,
    pub quantity: i64,
    pub idempotency_key: Uuid,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct ChangeStockReservation {
    pub reservation_id: StockReservationId,
    pub quantity: i64,
    pub idempotency_key: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockReservationCommandResult {
    pub reservation: StockReservation,
    pub stock_level: StockLevel,
    pub movement: Option<StockMovement>,
    pub replayed: bool,
}

#[derive(Debug, Error)]
pub enum StockReservationRepositoryError {
    #[error("Inventory item not found")]
    InventoryItemNotFound,
    #[error("Inventory item is retired")]
    InventoryItemRetired,
    #[error("Warehouse not found")]
    WarehouseNotFound,
    #[error("Warehouse is inactive")]
    WarehouseInactive,
    #[error("Stock level does not exist or available stock is insufficient")]
    InsufficientAvailableStock,
    #[error("Stock reservation not found")]
    ReservationNotFound,
    #[error("Reservation is not active or its expiry deadline has passed")]
    ReservationNotActive,
    #[error("Reservation quantity exceeds its remaining quantity")]
    ReservationQuantityExceeded,
    #[error("Idempotency key was already used for a different command")]
    IdempotencyConflict,
    #[error("Reservation data is invalid: {0}")]
    InvalidReservation(String),
    #[error("Stored reservation data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Stock reservation storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait StockReservationRepository: Send + Sync {
    async fn create_reservation(
        &self,
        command: CreateStockReservation,
    ) -> Result<StockReservationCommandResult, StockReservationRepositoryError>;

    async fn release_reservation(
        &self,
        command: ChangeStockReservation,
    ) -> Result<StockReservationCommandResult, StockReservationRepositoryError>;

    async fn fulfill_reservation(
        &self,
        command: ChangeStockReservation,
    ) -> Result<StockReservationCommandResult, StockReservationRepositoryError>;

    async fn expire_due_reservations(
        &self,
        now: DateTime<Utc>,
        limit: u32,
    ) -> Result<u64, StockReservationRepositoryError>;
}
