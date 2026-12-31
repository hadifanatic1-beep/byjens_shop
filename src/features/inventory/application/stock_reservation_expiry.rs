use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::features::inventory::application::ports::{
    StockReservationRepository, StockReservationRepositoryError,
};

#[derive(Debug, Clone, Copy)]
pub struct ExpireDueStockReservationsRequest {
    pub now: DateTime<Utc>,
    pub limit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpireDueStockReservationsResult {
    pub expired_count: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum ExpireDueStockReservationsError {
    #[error(transparent)]
    Repository(#[from] StockReservationRepositoryError),
}

pub struct ExpireDueStockReservations {
    repository: Arc<dyn StockReservationRepository>,
}

impl ExpireDueStockReservations {
    pub fn new(repository: Arc<dyn StockReservationRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        request: ExpireDueStockReservationsRequest,
    ) -> Result<ExpireDueStockReservationsResult, ExpireDueStockReservationsError> {
        let limit = request.limit.clamp(1, 500);
        let expired_count = self
            .repository
            .expire_due_reservations(request.now, limit)
            .await?;
        Ok(ExpireDueStockReservationsResult { expired_count })
    }
}
