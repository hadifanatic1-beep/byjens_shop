use std::sync::Arc;

use crate::features::inventory::application::{
    ListStockMovementHistory,
    ports::StockMovementReadRepository,
};

#[derive(Clone)]
pub struct InventoryReaderState {
    pub list_stock_movement_history: Arc<ListStockMovementHistory>,
}

impl InventoryReaderState {
    pub fn new(repository: Arc<dyn StockMovementReadRepository>) -> Self {
        Self {
            list_stock_movement_history: Arc::new(ListStockMovementHistory::new(repository)),
        }
    }
}
