use std::sync::Arc;

use crate::features::inventory::application::{
    FulfillStockReservation, GetStockMovement, ListStockMovementHistory, ReleaseStock,
    ReserveStock,
    ports::{StockMovementReadRepository, StockReservationRepository},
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

#[derive(Clone)]
pub struct InventoryWriterState {
    pub reserve_stock: Arc<ReserveStock>,
    pub release_stock: Arc<ReleaseStock>,
    pub fulfill_stock_reservation: Arc<FulfillStockReservation>,
}

impl InventoryWriterState {
    pub fn new(repository: Arc<dyn StockReservationRepository>) -> Self {
        Self {
            reserve_stock: Arc::new(ReserveStock::new(Arc::clone(&repository))),
            release_stock: Arc::new(ReleaseStock::new(Arc::clone(&repository))),
            fulfill_stock_reservation: Arc::new(FulfillStockReservation::new(repository)),
        }
    }
}
