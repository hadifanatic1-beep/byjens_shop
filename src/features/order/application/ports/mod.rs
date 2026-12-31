mod order_inventory_gateway;
mod order_repository;

pub use order_inventory_gateway::{
    OrderInventoryGateway, OrderInventoryGatewayError, ReleaseOrderLine, ReserveOrderLine,
};
pub use order_repository::{OrderRepository, OrderRepositoryError};

#[cfg(test)]
pub use order_inventory_gateway::MockOrderInventoryGateway;
#[cfg(test)]
pub use order_repository::MockOrderRepository;
