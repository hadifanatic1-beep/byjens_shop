mod inventory_repository;
mod stock_movement_repository;

pub use inventory_repository::{InventoryRepository, InventoryRepositoryError};
pub use stock_movement_repository::{
    MovementOperation, StockMovementDraft, StockMovementRepository,
    StockMovementRepositoryError, StockMovementResult,
};

#[cfg(test)]
pub use stock_movement_repository::MockStockMovementRepository;

#[cfg(test)]
pub use inventory_repository::MockInventoryRepository;
