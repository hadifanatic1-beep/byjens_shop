use std::sync::Arc;

use crate::{
    features::inventory::application::ports::{
        StockMovementHistoryFilter, StockMovementReadRepository, StockMovementReadRepositoryError,
    },
    features::inventory::domain::StockMovement,
    shared::pagination::PaginatedResult,
};

#[derive(Debug, thiserror::Error)]
pub enum ListStockMovementHistoryError {
    #[error(transparent)]
    Repository(#[from] StockMovementReadRepositoryError),
}

pub struct ListStockMovementHistory {
    repository: Arc<dyn StockMovementReadRepository>,
}

impl ListStockMovementHistory {
    pub fn new(repository: Arc<dyn StockMovementReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        filter: StockMovementHistoryFilter,
    ) -> Result<PaginatedResult<StockMovement>, ListStockMovementHistoryError> {
        Ok(self.repository.list_history(filter).await?)
    }
}
