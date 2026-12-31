use std::sync::Arc;

use chrono::{DateTime, Utc};
use thiserror::Error;

use crate::features::order::{
    application::ports::{OrderRepository, OrderRepositoryError},
    domain::OrderId,
};

const MAX_EXPIRY_BATCH_SIZE: i64 = 1_000;

pub struct ExpirePendingOrders {
    repository: Arc<dyn OrderRepository>,
}

impl ExpirePendingOrders {
    pub fn new(repository: Arc<dyn OrderRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<OrderId>, ExpirePendingOrdersError> {
        if !(1..=MAX_EXPIRY_BATCH_SIZE).contains(&limit) {
            return Err(ExpirePendingOrdersError::InvalidLimit);
        }

        self.repository
            .expire_due_orders(now, limit)
            .await
            .map_err(ExpirePendingOrdersError::Repository)
    }
}

#[derive(Debug, Error)]
pub enum ExpirePendingOrdersError {
    #[error("Order expiry batch size must be between 1 and {MAX_EXPIRY_BATCH_SIZE}")]
    InvalidLimit,
    #[error("Failed to expire pending-payment orders")]
    Repository(#[source] OrderRepositoryError),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::eq;

    use super::*;
    use crate::features::order::application::ports::MockOrderRepository;

    #[tokio::test]
    async fn expires_due_orders_using_the_requested_batch() {
        let now = Utc::now();
        let order_id = OrderId::new();
        let mut repository = MockOrderRepository::new();
        repository
            .expect_expire_due_orders()
            .with(eq(now), eq(25))
            .once()
            .returning(move |_, _| Ok(vec![order_id]));

        let use_case = ExpirePendingOrders::new(Arc::new(repository));
        let result = use_case.execute(now, 25).await.expect("expiry succeeds");

        assert_eq!(result, vec![order_id]);
    }

    #[tokio::test]
    async fn rejects_invalid_batch_sizes_without_calling_repository() {
        let repository = MockOrderRepository::new();
        let use_case = ExpirePendingOrders::new(Arc::new(repository));

        assert!(matches!(
            use_case.execute(Utc::now(), 0).await,
            Err(ExpirePendingOrdersError::InvalidLimit)
        ));
        assert!(matches!(
            use_case
                .execute(Utc::now(), MAX_EXPIRY_BATCH_SIZE + 1)
                .await,
            Err(ExpirePendingOrdersError::InvalidLimit)
        ));
    }
}
