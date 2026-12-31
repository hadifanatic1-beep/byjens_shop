mod order_inventory_gateway;
mod order_repository;
mod order_reservation_repository;
mod order_reservation_repository;

pub use order_inventory_gateway::{
    OrderInventoryGateway, OrderInventoryGatewayError, ReleaseOrderLine, ReserveOrderLine,
};
pub use order_repository::{OrderRepository, OrderRepositoryError};
pub use order_reservation_repository::{
    ClaimedOrderReservation, OrderItemReservationStatus, OrderReservationAttemptStatus,
    OrderReservationCompletion, OrderReservationLine, OrderReservationRepository,
    OrderReservationRepositoryError,
};
pub use order_reservation_repository::{
    ClaimedOrderReservation, OrderItemReservationStatus, OrderReservationAttemptStatus,
    OrderReservationCompletion, OrderReservationLine, OrderReservationRepository,
    OrderReservationRepositoryError,
};

#[cfg(test)]
pub use order_inventory_gateway::MockOrderInventoryGateway;
#[cfg(test)]
pub use order_repository::MockOrderRepository;

#[cfg(test)]
pub use order_reservation_repository::MockOrderReservationRepository;
