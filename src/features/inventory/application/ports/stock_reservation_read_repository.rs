use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::{
    features::inventory::domain::{
        InventoryItemId, ReservationReferenceType, StockReservation, StockReservationId,
        StockReservationStatus, WarehouseId,
    },
    shared::pagination::{PaginatedResult, Pagination},
};

#[derive(Debug, Clone)]
pub struct StockReservationHistoryFilter {
    pub inventory_item_id: Option<InventoryItemId>,
    pub warehouse_id: Option<WarehouseId>,
    pub reference_type: Option<ReservationReferenceType>,
    pub reference_id: Option<Uuid>,
    pub status: Option<StockReservationStatus>,
    pub expires_from: Option<DateTime<Utc>>,
    pub expires_to: Option<DateTime<Utc>>,
    pub pagination: Pagination,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockReservationEvent {
    pub id: Uuid,
    pub reservation_id: StockReservationId,
    pub sequence: i64,
    pub event_type: String,
    pub quantity: i64,
    pub remaining_quantity: i64,
    pub idempotency_key: Uuid,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Error)]
pub enum StockReservationReadRepositoryError {
    #[error("Stock reservation not found")]
    ReservationNotFound,
    #[error("Stored reservation data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Stock reservation read storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait StockReservationReadRepository: Send + Sync {
    async fn find_by_id(
        &self,
        id: StockReservationId,
    ) -> Result<StockReservation, StockReservationReadRepositoryError>;

    async fn list(
        &self,
        filter: StockReservationHistoryFilter,
    ) -> Result<PaginatedResult<StockReservation>, StockReservationReadRepositoryError>;

    async fn list_events(
        &self,
        reservation_id: StockReservationId,
        pagination: Pagination,
    ) -> Result<PaginatedResult<StockReservationEvent>, StockReservationReadRepositoryError>;
}
