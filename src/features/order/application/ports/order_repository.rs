use async_trait::async_trait;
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

    async fn find_by_id(
        &self,
        id: OrderId,
    ) -> Result<Option<Order>, OrderRepositoryError>;

    async fn find_by_number(
        &self,
        number: &OrderNumber,
    ) -> Result<Option<Order>, OrderRepositoryError>;
}
