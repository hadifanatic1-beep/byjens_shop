//! Order bounded context. Order stores immutable purchase-time snapshots and
//! references catalog, user and inventory identities without owning those domains.
pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod state;

pub use application::{
    ClaimedOrderReservation, OrderInventoryGateway, OrderInventoryGatewayError,
    OrderItemReservationStatus, OrderRepository, OrderRepositoryError,
    OrderReservationAttemptStatus, OrderReservationCompletion, OrderReservationLine,
    OrderReservationRepository, OrderReservationRepositoryError, OrderReservationWorkflowError,
    OrderReservationWorkflowOutcome, ProcessOrderReservations, ReservedOrderLine,
};
pub use infrastructure::{PostgresOrderRepository, PostgresOrderReservationRepository};
