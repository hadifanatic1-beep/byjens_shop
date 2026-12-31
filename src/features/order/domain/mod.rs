pub mod buyer_snapshot;
pub mod error;
pub mod money;
pub mod order;
pub mod order_item;
pub mod order_status;
pub mod shipping_address_snapshot;
pub mod value_objects;

pub use buyer_snapshot::BuyerSnapshot;
pub use error::OrderDomainError;
pub use money::{CurrencyCode, Money};
pub use order::Order;
pub use order_item::OrderItem;
pub use order_status::OrderStatus;
pub use shipping_address_snapshot::ShippingAddressSnapshot;
pub use value_objects::{BuyerId, OrderId, OrderItemId, OrderNumber, ProductId, ProductVariantId};

#[cfg(test)]
mod tests;
