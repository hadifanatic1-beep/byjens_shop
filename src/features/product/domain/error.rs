use thiserror::Error;

use super::value_objects::{ProductSlugError, ProductTitleEnError, ProductTitleFaError};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProductError {
    #[error(transparent)]
    TitleFa(#[from] ProductTitleFaError),

    #[error(transparent)]
    TitleEn(#[from] ProductTitleEnError),

    #[error(transparent)]
    Slug(#[from] ProductSlugError),

    #[error("Product description cannot exceed {max} characters")]
    DescriptionTooLong { max: usize },

    #[error("Attribute value cannot exceed {max} characters")]
    AttributeValueTooLong { max: usize },

    #[error("attribute value must have exactly one of an option or a free-form value")]
    InvalidAttributeValue,

    #[error("attribute value already exists for this product")]
    DuplicateAttributeValue,

    #[error("attribute value not found for this product")]
    AttributeValueNotFound,

    #[error("attribute value must not be empty")]
    EmptyAttributeValue,
}
