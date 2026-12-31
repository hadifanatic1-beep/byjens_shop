use thiserror::Error;

use super::value_objects::{
    MovementReasonCodeError, MovementSourceTypeError, WarehouseCodeError, WarehouseNameError,
};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum InventoryDomainError {
    #[error(transparent)]
    WarehouseCode(#[from] WarehouseCodeError),
    #[error(transparent)]
    WarehouseName(#[from] WarehouseNameError),
    #[error(transparent)]
    MovementReasonCode(#[from] MovementReasonCodeError),
    #[error(transparent)]
    MovementSourceType(#[from] MovementSourceTypeError),
    #[error("Stored warehouse timestamps are invalid")]
    InvalidStoredTimestamps,
    #[error("On-hand quantity cannot be negative")]
    NegativeOnHandQuantity,
    #[error("Reserved quantity cannot be negative")]
    NegativeReservedQuantity,
    #[error("Reserved quantity cannot exceed on-hand quantity")]
    ReservedExceedsOnHand,
    #[error("Movement sequence must be positive")]
    InvalidMovementSequence,
    #[error("Movement quantity cannot be zero")]
    ZeroMovementQuantity,
    #[error("Movement sign does not match its movement type")]
    InvalidMovementSign,
    #[error("Movement balance cannot be negative")]
    NegativeMovementBalance,
    #[error("Movement quantity arithmetic overflowed")]
    MovementQuantityOverflow,
    #[error("Movement reason is required")]
    MovementReasonRequired,
    #[error("Opening balance movement is invalid")]
    InvalidOpeningBalance,
    #[error("Persisted movement quantities are inconsistent")]
    InconsistentMovementQuantities,
    #[error("Last movement sequence cannot be negative")]
    NegativeLastMovementSequence,
    #[error("A non-zero stock balance requires a movement history")]
    StockLevelWithoutMovementHistory,
    #[error("Reservation reference type must be lower snake_case")]
    InvalidReservationReferenceType,
    #[error("Reservation quantity must be positive")]
    InvalidReservationQuantity,
    #[error("Reservation quantity accounting is inconsistent")]
    InvalidReservationAccounting,
    #[error("Reservation timestamps are inconsistent")]
    InvalidReservationTimestamps,
    #[error("Reservation status does not match its quantity accounting")]
    InvalidReservationStatus,
    #[error("Reservation quantity exceeds the remaining quantity")]
    ReservationQuantityExceeded,
    #[error("Reservation is not active")]
    ReservationNotActive,
    #[error("Reservation has passed its expiry deadline")]
    ReservationHasExpired,
    #[error("Reservation has no expiry deadline")]
    ReservationHasNoExpiry,
    #[error("Reservation is not yet expired")]
    ReservationNotYetExpired,
}
