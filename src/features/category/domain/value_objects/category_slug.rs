use std::fmt;

use thiserror::Error;

use crate::features::category::constraints::CATEGORY_SLUG_MAX_LENGTH;
use crate::shared::validation::patterns::SLUG_REGEX;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CategorySlug(String);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CategorySlugError {
    #[error("Category slug cannot be empty")]
    Empty,

    #[error("Category slug cannot exceed {max} characters")]
    TooLong { max: usize },

    #[error("Category slug has an invalid format")]
    InvalidFormat,
}

impl CategorySlug {
    pub const MAX_LENGTH: usize = CATEGORY_SLUG_MAX_LENGTH;

    pub fn new(value: impl Into<String>) -> Result<Self, CategorySlugError> {
        let value = value.into();
        let value = value.trim();

        if value.is_empty() {
            return Err(CategorySlugError::Empty);
        }

        if value.len() > Self::MAX_LENGTH {
            return Err(CategorySlugError::TooLong {
                max: Self::MAX_LENGTH,
            });
        }

        if !SLUG_REGEX.is_match(value) {
            return Err(CategorySlugError::InvalidFormat);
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

impl fmt::Display for CategorySlug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
