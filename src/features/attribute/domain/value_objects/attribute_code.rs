use std::fmt;

use crate::shared::validation::{CodeNormalizationError, normalize_code};

const MAX_CODE_LENGTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeCode(String);

impl AttributeCode {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeCodeError> {
        normalize_code(value, MAX_CODE_LENGTH)
            .map(Self)
            .map_err(AttributeCodeError::from)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttributeCodeError {
    #[error("Attribute code cannot be empty")]
    Empty,

    #[error("Attribute code cannot exceed 100 characters")]
    TooLong,

    #[error("Attribute code has an invalid format")]
    InvalidFormat,
}

impl From<CodeNormalizationError> for AttributeCodeError {
    fn from(error: CodeNormalizationError) -> Self {
        match error {
            CodeNormalizationError::Empty => Self::Empty,
            CodeNormalizationError::TooLong => Self::TooLong,
            CodeNormalizationError::InvalidFormat => Self::InvalidFormat,
        }
    }
}

impl fmt::Display for AttributeCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
