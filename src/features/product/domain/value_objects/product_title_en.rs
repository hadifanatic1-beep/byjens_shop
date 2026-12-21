use std::fmt;

use thiserror::Error;

use crate::features::product::constraints::PRODUCT_TITLE_EN_MAX_LENGTH;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProductTitleEn(String);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProductTitleEnError {
    #[error("English product title cannot be empty")]
    Empty,

    #[error("English product title cannot exceed {max} characters")]
    TooLong { max: usize },
}

impl ProductTitleEn {
    pub fn new(value: impl Into<String>) -> Result<Self, ProductTitleEnError> {
        let value = value.into();
        let value = value.trim();

        if value.is_empty() {
            return Err(ProductTitleEnError::Empty);
        }

        if value.chars().count() > PRODUCT_TITLE_EN_MAX_LENGTH {
            return Err(ProductTitleEnError::TooLong {
                max: PRODUCT_TITLE_EN_MAX_LENGTH,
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

impl fmt::Display for ProductTitleEn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
