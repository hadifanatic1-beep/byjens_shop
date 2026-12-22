use thiserror::Error;

use super::value_objects::{
    AttributeCodeError, AttributeOptionCodeError, AttributeOptionTitleError, AttributeTitleError,
    AttributeUnitError,
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AttributeError {
    // Value Object errors
    #[error(transparent)]
    InvalidCode(#[from] AttributeCodeError),

    #[error(transparent)]
    InvalidTitle(#[from] AttributeTitleError),

    #[error(transparent)]
    InvalidUnit(#[from] AttributeUnitError),

    #[error("Stored attribute status is invalid")]
    InvalidStoredStatus,

    #[error("Stored attribute data type is invalid")]
    InvalidStoredDataType,

    #[error(transparent)]
    InvalidOptionCode(#[from] AttributeOptionCodeError),

    #[error(transparent)]
    InvalidOptionTitle(#[from] AttributeOptionTitleError),

    #[error("Stored attribute description is invalid")]
    InvalidStoredDescription,

    // Attribute rules
    #[error("Attribute does not support options")]
    OptionsNotSupported,

    #[error("Multi-select attributes are not operationally supported")]
    MultiSelectNotSupported,

    #[error("Attribute must have at least one active option")]
    NoActiveOptions,

    #[error("Attribute is not in draft status")]
    NotDraft,

    #[error("Attribute is archived")]
    Archived,

    #[error("Attribute cannot have a unit for this data type")]
    UnitNotSupported,

    #[error("Attribute description is too long")]
    DescriptionTooLong,

    #[error("Stored attribute creation time cannot be later than its update time")]
    InvalidStoredTimestamps,

    #[error("Attribute operation timestamp cannot be earlier than its last update time")]
    InvalidOperationTimestamp,

    // Attribute option rules
    #[error("Attribute option was not found")]
    OptionNotFound,

    #[error("Attribute option ID already exists")]
    DuplicateOptionId,

    #[error("Attribute option code already exists")]
    DuplicateOptionCode,

    #[error("Attribute option is already active")]
    OptionAlreadyActive,

    #[error("Attribute option is already inactive")]
    OptionAlreadyInactive,

    // Ordering rules
    #[error("Sort position is invalid")]
    InvalidSortPosition,

    #[error("Attribute option sort order has reached its maximum value")]
    OptionSortOrderOverflow,

    #[error("Attribute option sort order must be positive")]
    InvalidOptionSortOrder,

    #[error("Attribute option sort order already exists")]
    DuplicateOptionSortOrder,
}
