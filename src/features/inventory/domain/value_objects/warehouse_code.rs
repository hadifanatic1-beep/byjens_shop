use std::fmt;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WarehouseCode(String);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WarehouseCodeError {
    #[error("Warehouse code cannot be empty")]
    Empty,
    #[error("Warehouse code cannot exceed {max} characters")]
    TooLong { max: usize },
    #[error("Warehouse code must contain uppercase letters, digits, and single hyphens only")]
    InvalidFormat,
}

impl WarehouseCode {
    pub const MAX_LENGTH: usize = 32;

    pub fn new(value: impl Into<String>) -> Result<Self, WarehouseCodeError> {
        let value = value.into();
        let value = value.trim().to_ascii_uppercase();
        if value.is_empty() {
            return Err(WarehouseCodeError::Empty);
        }
        if value.len() > Self::MAX_LENGTH {
            return Err(WarehouseCodeError::TooLong {
                max: Self::MAX_LENGTH,
            });
        }

        let bytes = value.as_bytes();
        let valid = bytes.first().is_some_and(u8::is_ascii_alphanumeric)
            && bytes.last().is_some_and(u8::is_ascii_alphanumeric)
            && bytes.iter().enumerate().all(|(index, byte)| {
                byte.is_ascii_uppercase()
                    || byte.is_ascii_digit()
                    || (*byte == b'-'
                        && index > 0
                        && index + 1 < bytes.len()
                        && bytes[index - 1] != b'-')
            });
        if !valid {
            return Err(WarehouseCodeError::InvalidFormat);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl fmt::Display for WarehouseCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
