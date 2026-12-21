use super::code_rules::{CodeError, normalize_code};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeOptionCode(String);

impl AttributeOptionCode {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeOptionCodeError> {
        normalize_code(value)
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

impl From<CodeError> for AttributeOptionCodeError {
    fn from(error: CodeError) -> Self {
        match error {
            CodeError::Empty => Self::Empty,
            CodeError::TooLong => Self::TooLong,
            CodeError::InvalidFormat => Self::InvalidFormat,
        }
    }
}
