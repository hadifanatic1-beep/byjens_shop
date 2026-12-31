use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;

use crate::features::order::domain::{Order, OrderId, OrderNumber};

#[derive(Debug, Error)]
pub enum OrderRepositoryError {
    #[error("An order with this number already exists")]
    DuplicateOrderNumber,
    #[error("Stored order data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Order storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OrderRepository: Send + Sync {
    async fn insert(&self, order: Order) -> Result<Order, OrderRepositoryError>;

    /// Atomically persists a checkout order and its durable inventory-reservation intents.
    /// A worker can only observe the attempt after the order and all of its lines commit.
    async fn insert_with_reservation(
        &self,
        order: Order,
        warehouse_code: &str,
    ) -> Result<Order, OrderRepositoryError>;

    /// Atomically expires due pending-payment orders.
    async fn expire_due_orders(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<OrderId>, OrderRepositoryError>;

    async fn find_by_id(&self, id: OrderId) -> Result<Option<Order>, OrderRepositoryError>;

    async fn find_by_number(
        &self,
        number: &OrderNumber,
    ) -> Result<Option<Order>, OrderRepositoryError>;
}
