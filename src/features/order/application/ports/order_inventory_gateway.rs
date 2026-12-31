use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ReserveOrderLine {
    pub order_id: Uuid,
    pub warehouse_code: String,
    pub product_id: Uuid,
    pub variant_id: Option<Uuid>,
    pub quantity: i64,
    pub idempotency_key: Uuid,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub struct ReservedOrderLine {
    pub inventory_item_id: Uuid,
    pub reservation_id: Uuid,
}

#[derive(Debug, Clone)]
pub struct ReleaseOrderLine {
    pub reservation_id: Uuid,
    pub quantity: i64,
    pub idempotency_key: Uuid,
}

#[derive(Debug, Error)]
pub enum OrderInventoryGatewayError {
    #[error("Order item is not registered as a sellable inventory item")]
    SellableItemNotFound,
    #[error("Configured reservation warehouse was not found or is inactive")]
    WarehouseUnavailable,
    #[error("Inventory item is unavailable")]
    InventoryItemUnavailable,
    #[error("The warehouse does not have enough available stock")]
    InsufficientStock,
    #[error("The order reservation deadline has passed")]
    ReservationExpired,
    #[error("Inventory reservation idempotency key conflicts with an existing command")]
    IdempotencyConflict,
    #[error("Inventory reservation operation failed: {0}")]
    OperationFailed(String),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OrderInventoryGateway: Send + Sync {
    async fn reserve(
        &self,
        request: ReserveOrderLine,
    ) -> Result<ReservedOrderLine, OrderInventoryGatewayError>;

    async fn release(&self, request: ReleaseOrderLine) -> Result<(), OrderInventoryGatewayError>;
}
