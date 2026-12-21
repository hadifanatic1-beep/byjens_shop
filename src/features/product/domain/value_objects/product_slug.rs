use std::fmt;

use thiserror::Error;

use crate::features::product::constraints::PRODUCT_SLUG_MAX_LENGTH;
use crate::shared::validation::patterns::SLUG_REGEX;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProductSlug(String);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProductSlugError {
    #[error("Product slug cannot be empty")]
    Empty,

    #[error("Product slug cannot exceed {max} characters")]
    TooLong { max: usize },

    #[error("Product slug has an invalid format")]
    InvalidFormat,
}

impl ProductSlug {
    pub const MAX_LENGTH: usize = PRODUCT_SLUG_MAX_LENGTH;

    pub fn new(value: impl Into<String>) -> Result<Self, ProductSlugError> {
        let value = value.into();
        let value = value.trim();

        if value.is_empty() {
            return Err(ProductSlugError::Empty);
        }

        if value.chars().count() > Self::MAX_LENGTH {
            return Err(ProductSlugError::TooLong {
                max: Self::MAX_LENGTH,
            });
        }

        if !SLUG_REGEX.is_match(value) {
            return Err(ProductSlugError::InvalidFormat);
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

impl fmt::Display for ProductSlug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
