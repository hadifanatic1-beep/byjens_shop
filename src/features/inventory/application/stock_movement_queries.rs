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

#[derive(Debug, thiserror::Error)]
pub enum GetStockMovementError {
    #[error(transparent)]
    Repository(#[from] StockMovementReadRepositoryError),
}

pub struct GetStockMovement {
    repository: Arc<dyn StockMovementReadRepository>,
}

impl GetStockMovement {
    pub fn new(repository: Arc<dyn StockMovementReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        inventory_item_id: crate::features::inventory::domain::InventoryItemId,
        warehouse_id: crate::features::inventory::domain::WarehouseId,
        movement_id: crate::features::inventory::domain::StockMovementId,
    ) -> Result<StockMovement, GetStockMovementError> {
        Ok(self
            .repository
            .find_by_id(inventory_item_id, warehouse_id, movement_id)
            .await?)
    }
}
