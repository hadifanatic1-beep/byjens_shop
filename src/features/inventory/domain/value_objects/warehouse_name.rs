use std::fmt;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WarehouseName(String);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WarehouseNameError {
    #[error("Warehouse name cannot be empty")]
    Empty,
    #[error("Warehouse name cannot exceed {max} characters")]
    TooLong { max: usize },
}

impl WarehouseName {
    pub const MAX_LENGTH: usize = 120;

    pub fn new(value: impl Into<String>) -> Result<Self, WarehouseNameError> {
        let value = value.into();
        let value = value.trim();
        if value.is_empty() {
            return Err(WarehouseNameError::Empty);
        }
        if value.chars().count() > Self::MAX_LENGTH {
            return Err(WarehouseNameError::TooLong {
                max: Self::MAX_LENGTH,
            });
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl fmt::Display for WarehouseName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
