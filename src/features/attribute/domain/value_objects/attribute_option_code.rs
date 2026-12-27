use crate::shared::validation::{CodeNormalizationError, normalize_code};

const MAX_CODE_LENGTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeOptionCode(String);

impl AttributeOptionCode {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeOptionCodeError> {
        normalize_code(value, MAX_CODE_LENGTH)
            .map(Self)
            .map_err(AttributeOptionCodeError::from)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttributeOptionCodeError {
    #[error("Attribute option code cannot be empty")]
    Empty,

    #[error("Attribute option code cannot exceed 100 characters")]
    TooLong,

    #[error("Attribute option code has an invalid format")]
    InvalidFormat,
}

impl From<CodeNormalizationError> for AttributeOptionCodeError {
    fn from(error: CodeNormalizationError) -> Self {
        match error {
            CodeNormalizationError::Empty => Self::Empty,
            CodeNormalizationError::TooLong => Self::TooLong,
            CodeNormalizationError::InvalidFormat => Self::InvalidFormat,
        }
    }
}
