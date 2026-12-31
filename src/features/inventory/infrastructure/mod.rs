pub mod persistence;

pub use persistence::{
    PostgresInventoryRepository, PostgresStockMovementReadRepository,
    PostgresStockMovementRepository,
};
