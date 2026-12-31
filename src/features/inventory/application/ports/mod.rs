mod inventory_repository;
mod stock_movement_repository;

pub use inventory_repository::{InventoryRepository, InventoryRepositoryError};
pub use stock_movement_repository::{
    MockStockMovementRepository, MovementOperation, StockMovementDraft,
    StockMovementRepository, StockMovementRepositoryError, StockMovementResult,
};

#[cfg(test)]
pub use inventory_repository::MockInventoryRepository;
