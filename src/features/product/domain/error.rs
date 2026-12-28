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

    #[error("product price cannot be negative")]
    InvalidPrice,

    #[error("product currency must be a three-letter code")]
    InvalidCurrency,

    #[error("product stock quantity cannot be negative")]
    InvalidStockQuantity,

    #[error("product image URL must be an absolute http(s) URL or a site-relative path")]
    InvalidImageUrl,

    #[error("product image alt text cannot exceed {max} characters")]
    ImageAltTooLong { max: usize },

    #[error("product has a duplicate image URL")]
    DuplicateImage,

    #[error("variant SKU cannot exceed {max} characters")]
    VariantSkuTooLong { max: usize },

    #[error("variant combination cannot be empty")]
    EmptyVariantCombination,

    #[error("variant combination has a duplicate attribute")]
    DuplicateVariantAttribute,
}
