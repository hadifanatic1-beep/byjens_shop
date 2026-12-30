mod inventory_repository;

pub use inventory_repository::{InventoryRepository, InventoryRepositoryError};

#[cfg(test)]
pub use inventory_repository::MockInventoryRepository;
