use std::fmt;

use super::code_rules::{CodeError, normalize_code};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProductTypeCode(String);

impl ProductTypeCode {
    pub fn new(value: impl Into<String>) -> Result<Self, ProductTypeCodeError> {
        normalize_code(value)
            .map(Self)
            .map_err(ProductTypeCodeError::from)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProductTypeCodeError {
    #[error("Product type code cannot be empty")]
    Empty,

    #[error("Product type code cannot exceed 100 characters")]
    TooLong,

    #[error("Product type code has an invalid format")]
    InvalidFormat,
}

impl From<CodeError> for ProductTypeCodeError {
    fn from(error: CodeError) -> Self {
        match error {
            CodeError::Empty => Self::Empty,
            CodeError::TooLong => Self::TooLong,
            CodeError::InvalidFormat => Self::InvalidFormat,
        }
    }
}

impl fmt::Display for ProductTypeCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
