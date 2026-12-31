pub mod error;
pub mod inventory_item;
pub mod reservation;
pub mod stock_level;
pub mod stock_movement;
pub mod value_objects;
pub mod warehouse;

pub use error::InventoryDomainError;
pub use inventory_item::{InventoryItem, InventoryItemStatus};
pub use reservation::{
    ReservationEventKind, ReservationReferenceType, ReservationTransition,
    StockReservation, StockReservationStatus,
};
pub use stock_level::StockLevel;
pub use stock_movement::{MovementSource, StockMovement, StockMovementType};
pub use value_objects::{
    InventoryItemId, MovementReasonCode, MovementReasonCodeError, MovementSourceType,
    MovementSourceTypeError, StockMovementId, StockReservationId, WarehouseCode,
    WarehouseCodeError, WarehouseId,
    WarehouseName, WarehouseNameError, WarehouseStatus,
};
pub use warehouse::Warehouse;

#[cfg(test)]
mod tests;
