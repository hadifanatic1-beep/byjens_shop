use thiserror::Error;

use super::value_objects::AxisConfigVersionNoError;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AxisConfigError {
    #[error(transparent)]
    InvalidVersionNo(#[from] AxisConfigVersionNoError),

    #[error("Stored axis configuration version state is invalid")]
    InvalidStoredState,

    #[error("Axis configuration version is already sealed")]
    AlreadySealed,

    #[error("Axis is already part of this axis configuration version")]
    DuplicateAxis,

    #[error("Axis is not part of this axis configuration version")]
    AxisNotFound,

    #[error("Axis configuration operation timestamp cannot be earlier than its creation time")]
    InvalidOperationTimestamp,
}
