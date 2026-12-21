use std::fmt;

use super::code_rules::{CodeError, normalize_code};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttributeCode(String);

impl AttributeCode {
    pub fn new(value: impl Into<String>) -> Result<Self, AttributeCodeError> {
        normalize_code(value)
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

impl From<CodeError> for AttributeCodeError {
    fn from(error: CodeError) -> Self {
        match error {
            CodeError::Empty => Self::Empty,
            CodeError::TooLong => Self::TooLong,
            CodeError::InvalidFormat => Self::InvalidFormat,
        }
    }
}

impl fmt::Display for AttributeCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
