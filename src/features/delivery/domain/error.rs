use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DeliveryAddressError {
    #[error("delivery address label is invalid")]
    InvalidLabel,
    #[error("recipient name is invalid")]
    InvalidRecipientName,
    #[error("recipient phone is invalid")]
    InvalidRecipientPhone,
    #[error("country code must be a two-letter ISO-style code")]
    InvalidCountryCode,
    #[error("region is invalid")]
    InvalidRegion,
    #[error("city is invalid")]
    InvalidCity,
    #[error("postal code is invalid")]
    InvalidPostalCode,
    #[error("address line is invalid")]
    InvalidAddressLine,
    #[error("latitude and longitude must both be absent or valid coordinates")]
    InvalidCoordinates,
    #[error("delivery address timestamps are inconsistent")]
    InvalidTimestamps,
}
