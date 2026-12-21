use thiserror::Error;

use super::value_objects::{CategorySlugError, CategoryTitleEnError, CategoryTitleFaError};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CategoryError {
    #[error(transparent)]
    TitleFa(#[from] CategoryTitleFaError),

    #[error(transparent)]
    TitleEn(#[from] CategoryTitleEnError),

    #[error(transparent)]
    Slug(#[from] CategorySlugError),

    #[error("A category cannot be its own parent")]
    SelfParenting,
}
