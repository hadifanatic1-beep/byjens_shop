use std::sync::Arc;

use crate::features::inventory::application::{
    GetStockMovement, ListStockMovementHistory, ports::StockMovementReadRepository,
};

#[derive(Clone)]
pub struct InventoryReaderState {
    pub list_stock_movement_history: Arc<ListStockMovementHistory>,
    pub get_stock_movement: Arc<GetStockMovement>,
}

impl InventoryReaderState {
    pub fn new(repository: Arc<dyn StockMovementReadRepository>) -> Self {
        Self {
            list_stock_movement_history: Arc::new(ListStockMovementHistory::new(Arc::clone(
                &repository,
            ))),
            get_stock_movement: Arc::new(GetStockMovement::new(repository)),
        }
    }
}
