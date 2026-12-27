use thiserror::Error;

use super::value_objects::{ProductTypeCodeError, ProductTypeTitleError};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProductTypeError {
    // Value Object errors
    #[error(transparent)]
    InvalidCode(#[from] ProductTypeCodeError),

    #[error(transparent)]
    InvalidTitle(#[from] ProductTypeTitleError),

    #[error("Stored product type status is invalid")]
    InvalidStoredStatus,

    #[error("Stored product type description is invalid")]
    InvalidStoredDescription,

    // Product type rules
    #[error("Product type description is too long")]
    DescriptionTooLong,

    #[error("Product type is not in draft status")]
    NotDraft,

    #[error("Product type is archived")]
    Archived,

    #[error("Stored product type creation time cannot be later than its update time")]
    InvalidStoredTimestamps,

    #[error("Product type operation timestamp cannot be earlier than its last update time")]
    InvalidOperationTimestamp,
}
