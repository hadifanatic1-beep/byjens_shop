use std::fmt;

use thiserror::Error;

use crate::features::category::constraints::CATEGORY_TITLE_EN_MAX_LENGTH;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CategoryTitleEn(String);

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CategoryTitleEnError {
    #[error("English category title cannot be empty")]
    Empty,

    #[error("English category title cannot exceed {max} characters")]
    TooLong { max: usize },
}

impl CategoryTitleEn {
    pub fn new(value: impl Into<String>) -> Result<Self, CategoryTitleEnError> {
        let value = value.into();
        let value = value.trim();

        if value.is_empty() {
            return Err(CategoryTitleEnError::Empty);
        }

        if value.chars().count() > CATEGORY_TITLE_EN_MAX_LENGTH {
            return Err(CategoryTitleEnError::TooLong {
                max: CATEGORY_TITLE_EN_MAX_LENGTH,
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

impl fmt::Display for CategoryTitleEn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
