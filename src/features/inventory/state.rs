use std::sync::Arc;

use crate::features::inventory::application::{
    ExpireDueStockReservations, FulfillStockReservation, GetStockMovement, GetStockReservation,
    ListStockMovementHistory, ListStockReservationEvents, ListStockReservations, ReleaseStock,
    ReserveStock,
    ports::{
        StockMovementReadRepository, StockReservationReadRepository, StockReservationRepository,
    },
};

#[derive(Clone)]
pub struct InventoryReaderState {
    pub list_stock_movement_history: Arc<ListStockMovementHistory>,
    pub get_stock_movement: Arc<GetStockMovement>,
    pub get_stock_reservation: Arc<GetStockReservation>,
    pub list_stock_reservations: Arc<ListStockReservations>,
    pub list_stock_reservation_events: Arc<ListStockReservationEvents>,
}

impl InventoryReaderState {
    pub fn new(
        movement_repository: Arc<dyn StockMovementReadRepository>,
        reservation_repository: Arc<dyn StockReservationReadRepository>,
    ) -> Self {
        Self {
            list_stock_movement_history: Arc::new(ListStockMovementHistory::new(Arc::clone(
                &movement_repository,
            ))),
            get_stock_movement: Arc::new(GetStockMovement::new(movement_repository)),
            get_stock_reservation: Arc::new(GetStockReservation::new(Arc::clone(
                &reservation_repository,
            ))),
            list_stock_reservations: Arc::new(ListStockReservations::new(Arc::clone(
                &reservation_repository,
            ))),
            list_stock_reservation_events: Arc::new(ListStockReservationEvents::new(
                reservation_repository,
            )),
        }
    }
}

#[derive(Clone)]
pub struct InventoryWriterState {
    pub reserve_stock: Arc<ReserveStock>,
    pub release_stock: Arc<ReleaseStock>,
    pub fulfill_stock_reservation: Arc<FulfillStockReservation>,
    pub expire_due_stock_reservations: Arc<ExpireDueStockReservations>,
}

impl InventoryWriterState {
    pub fn new(repository: Arc<dyn StockReservationRepository>) -> Self {
        Self {
            reserve_stock: Arc::new(ReserveStock::new(Arc::clone(&repository))),
            release_stock: Arc::new(ReleaseStock::new(Arc::clone(&repository))),
            fulfill_stock_reservation: Arc::new(FulfillStockReservation::new(Arc::clone(
                &repository,
            ))),
            expire_due_stock_reservations: Arc::new(ExpireDueStockReservations::new(repository)),
        }
    }
}
