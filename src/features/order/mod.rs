//! Order bounded context. Order stores immutable purchase-time snapshots and
//! references catalog, user and inventory identities without owning those domains.
pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::{
    OrderInventoryGateway, OrderInventoryGatewayError, OrderRepository, OrderRepositoryError,
};
pub use infrastructure::PostgresOrderRepository;
