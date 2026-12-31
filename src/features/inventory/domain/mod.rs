pub mod error;
pub mod inventory_item;
pub mod stock_level;
pub mod value_objects;
pub mod warehouse;

pub use error::InventoryDomainError;
pub use inventory_item::{InventoryItem, InventoryItemStatus};
pub use stock_level::StockLevel;
pub use value_objects::{
    InventoryItemId, WarehouseCode, WarehouseCodeError, WarehouseId, WarehouseName,
    WarehouseNameError, WarehouseStatus,
};
pub use warehouse::Warehouse;

#[cfg(test)]
mod tests;
