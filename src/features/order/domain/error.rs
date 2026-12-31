use thiserror::Error;

use super::value_objects::OrderNumberError;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum OrderDomainError {
    #[error(transparent)]
    OrderNumber(#[from] OrderNumberError),
    #[error("buyer first or last name is invalid")]
    InvalidBuyerName,
    #[error("buyer email is invalid")]
    InvalidBuyerEmail,
    #[error("buyer phone is invalid")]
    InvalidBuyerPhone,
    #[error("shipping address is invalid")]
    InvalidShippingAddress,
    #[error("latitude and longitude must both be absent or valid coordinates")]
    InvalidCoordinates,
    #[error("order must contain at least one item")]
    OrderMustHaveItems,
    #[error("order contains a duplicate sellable item")]
    DuplicateOrderItem,
    #[error("order item title is invalid")]
    InvalidItemTitle,
    #[error("order item SKU is too long")]
    ItemSkuTooLong,
    #[error("order quantity must be positive")]
    InvalidQuantity,
    #[error("unit price cannot be negative")]
    InvalidUnitPrice,
    #[error("currency code must contain exactly three ASCII letters")]
    InvalidCurrency,
    #[error("order item currency does not match order currency")]
    CurrencyMismatch,
    #[error("money arithmetic overflowed")]
    MoneyOverflow,
    #[error("persisted order totals do not match its item snapshots")]
    InvalidAggregateTotals,
    #[error("invalid order status transition")]
    InvalidStatusTransition,
    #[error("order cannot be cancelled after fulfillment has started")]
    OrderCannotBeCancelledAfterFulfillment,
    #[error("fulfillment quantity exceeds the unfulfilled quantity")]
    FulfillmentQuantityExceeded,
    #[error("order item was not found")]
    OrderItemNotFound,
    #[error("order timestamps are inconsistent")]
    InvalidTimestamps,
    #[error("order reservation expiry must be after creation")]
    InvalidReservationExpiry,
}
