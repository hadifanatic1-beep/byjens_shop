use std::fmt;

use crate::shared::validation::{CodeNormalizationError, normalize_code};

const MAX_CODE_LENGTH: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProductTypeCode(String);

impl ProductTypeCode {
    pub fn new(value: impl Into<String>) -> Result<Self, ProductTypeCodeError> {
        normalize_code(value, MAX_CODE_LENGTH)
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

impl From<CodeNormalizationError> for ProductTypeCodeError {
    fn from(error: CodeNormalizationError) -> Self {
        match error {
            CodeNormalizationError::Empty => Self::Empty,
            CodeNormalizationError::TooLong => Self::TooLong,
            CodeNormalizationError::InvalidFormat => Self::InvalidFormat,
        }
    }
}

impl fmt::Display for ProductTypeCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
