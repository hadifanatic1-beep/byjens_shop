use std::sync::Arc;

use crate::{
    features::inventory::{
        application::ports::{
            StockReservationEvent, StockReservationHistoryFilter, StockReservationReadRepository,
            StockReservationReadRepositoryError,
        },
        domain::{StockReservation, StockReservationId},
    },
    shared::pagination::{PaginatedResult, Pagination},
};

#[derive(Debug, thiserror::Error)]
pub enum StockReservationQueryError {
    #[error(transparent)]
    Repository(#[from] StockReservationReadRepositoryError),
}

pub struct GetStockReservation {
    repository: Arc<dyn StockReservationReadRepository>,
}

impl GetStockReservation {
    pub fn new(repository: Arc<dyn StockReservationReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        id: StockReservationId,
    ) -> Result<StockReservation, StockReservationQueryError> {
        Ok(self.repository.find_by_id(id).await?)
    }
}

pub struct ListStockReservations {
    repository: Arc<dyn StockReservationReadRepository>,
}

impl ListStockReservations {
    pub fn new(repository: Arc<dyn StockReservationReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        filter: StockReservationHistoryFilter,
    ) -> Result<PaginatedResult<StockReservation>, StockReservationQueryError> {
        Ok(self.repository.list(filter).await?)
    }
}

pub struct ListStockReservationEvents {
    repository: Arc<dyn StockReservationReadRepository>,
}

impl ListStockReservationEvents {
    pub fn new(repository: Arc<dyn StockReservationReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        id: StockReservationId,
        pagination: Pagination,
    ) -> Result<PaginatedResult<StockReservationEvent>, StockReservationQueryError> {
        Ok(self.repository.list_events(id, pagination).await?)
    }
}
