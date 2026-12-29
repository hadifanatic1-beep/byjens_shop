use std::fmt;

use thiserror::Error;

use crate::features::product::constraints::PRODUCT_VARIANT_SKU_MAX_LENGTH;

/// A stock-keeping unit code. Normalization trims whitespace and
/// preserves the original casing; case-insensitive uniqueness is
/// a repository/database concern, not a domain rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Sku(String);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SkuError {
    #[error("SKU cannot be empty")]
    Empty,

    #[error("SKU cannot exceed {max} characters")]
    TooLong { max: usize },
}

impl Sku {
    pub const MAX_LENGTH: usize = PRODUCT_VARIANT_SKU_MAX_LENGTH;

    pub fn new(value: impl Into<String>) -> Result<Self, SkuError> {
        let value = value.into().trim().to_owned();

        if value.is_empty() {
            return Err(SkuError::Empty);
        }

        if value.chars().count() > Self::MAX_LENGTH {
            return Err(SkuError::TooLong {
                max: Self::MAX_LENGTH,
            });
        }

        Ok(Self(value))
    }

    /// Normalizes an optional SKU input: `None` and blank input
    /// both become `None`.
    pub fn normalize(value: Option<String>) -> Result<Option<Self>, SkuError> {
        let Some(value) = value else {
            return Ok(None);
        };

        if value.trim().is_empty() {
            return Ok(None);
        }

        Ok(Some(Self::new(value)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl fmt::Display for Sku {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
