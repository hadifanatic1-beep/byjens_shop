use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderReservationAttemptStatus {
    Reserving,
    Compensating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderItemReservationStatus {
    Pending,
    Reserved,
    ReleasePending,
    Released,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderReservationCompletion {
    Reserved,
    Compensated,
}

#[derive(Debug, Clone)]
pub struct OrderReservationLine {
    pub order_item_id: Uuid,
    pub product_id: Uuid,
    pub variant_id: Option<Uuid>,
    pub quantity: i64,
    pub inventory_item_id: Option<Uuid>,
    pub reservation_id: Option<Uuid>,
    pub idempotency_key: Uuid,
    pub release_idempotency_key: Uuid,
    pub status: OrderItemReservationStatus,
}

#[derive(Debug, Clone)]
pub struct ClaimedOrderReservation {
    pub order_id: Uuid,
    pub warehouse_code: String,
    pub reservation_expires_at: DateTime<Utc>,
    pub claim_token: Uuid,
    pub claimed_until: DateTime<Utc>,
    pub status: OrderReservationAttemptStatus,
    pub lines: Vec<OrderReservationLine>,
}

#[derive(Debug, Error)]
pub enum OrderReservationRepositoryError {
    #[error("Order was not found")]
    OrderNotFound,
    #[error("Order reservation attempt conflicts with existing state")]
    Conflict,
    #[error("Reservation claim lease was lost or expired")]
    LeaseLost,
    #[error("Reservation data stored in the database is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Reservation lease duration must be greater than zero and fit in seconds")]
    InvalidLeaseDuration,
    #[error("Order reservation storage error: {0}")]
    Storage(String),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OrderReservationRepository: Send + Sync {
    /// Creates the durable attempt and one line intent per order item.
    /// Repeated calls are safe and preserve the original idempotency keys.
    async fn initialize(
        &self,
        order_id: Uuid,
        warehouse_code: &str,
    ) -> Result<(), OrderReservationRepositoryError>;

    /// Atomically claims one pending or expired attempt for a worker.
    async fn claim_next(
        &self,
        lease: Duration,
    ) -> Result<Option<ClaimedOrderReservation>, OrderReservationRepositoryError>;

    /// Extends a live claim while a worker is processing a large order.
    async fn renew_claim(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        lease: Duration,
    ) -> Result<DateTime<Utc>, OrderReservationRepositoryError>;

    /// Persists the result of a successful Inventory reserve call.
    async fn record_reserved(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Uuid,
        inventory_item_id: Uuid,
        reservation_id: Uuid,
    ) -> Result<(), OrderReservationRepositoryError>;

    /// Switches the attempt into compensation mode after a definitive
    /// reservation failure.
    async fn begin_compensation(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
    ) -> Result<(), OrderReservationRepositoryError>;

    /// Persists release intent before calling Inventory.
    async fn mark_release_pending(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Uuid,
    ) -> Result<(), OrderReservationRepositoryError>;

    /// Persists successful compensation for a previously reserved line.
    async fn record_released(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Uuid,
    ) -> Result<(), OrderReservationRepositoryError>;

    /// Marks a line as definitively failed when no Inventory reservation
    /// was created for it.
    async fn record_line_failed(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Uuid,
        reason: &str,
    ) -> Result<(), OrderReservationRepositoryError>;

    /// Completes the attempt only when every line has reached the matching
    /// terminal state. Compensation completion is persisted as 'failed'.
    async fn complete(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        completion: OrderReservationCompletion,
    ) -> Result<(), OrderReservationRepositoryError>;

    /// Releases a claim after a transient error so another worker can retry.
    /// The durable line state and idempotency keys are left unchanged.
    async fn release_claim(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        last_error: &str,
    ) -> Result<(), OrderReservationRepositoryError>;
}
