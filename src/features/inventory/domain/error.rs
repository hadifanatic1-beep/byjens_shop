use thiserror::Error;

use super::value_objects::{WarehouseCodeError, WarehouseNameError};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum InventoryDomainError {
    #[error(transparent)]
    WarehouseCode(#[from] WarehouseCodeError),
    #[error(transparent)]
    WarehouseName(#[from] WarehouseNameError),
    #[error("Stored warehouse timestamps are invalid")]
    InvalidStoredTimestamps,
    #[error("On-hand quantity cannot be negative")]
    NegativeOnHandQuantity,
    #[error("Reserved quantity cannot be negative")]
    NegativeReservedQuantity,
    #[error("Reserved quantity cannot exceed on-hand quantity")]
    ReservedExceedsOnHand,
}
