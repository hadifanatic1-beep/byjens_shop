use thiserror::Error;

use crate::shared::kernel::AttributeOptionId;

/// Contract types for attribute-value validation between the
/// `product` and `attribute` features.
///
/// These types are the data contract of the product-defined
/// `AttributeCatalog` port: product depends on this contract, and
/// the attribute feature implements the port against it. They live
/// here, in `shared::contracts`, defined once, so neither feature's
/// application layer depends on the other feature's application
/// layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValueCandidate {
    OptionValue(AttributeOptionId),
    FreeValue(String),
}

/// A value that passed validation, in normalized form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedAttributeValue {
    OptionValue(AttributeOptionId),
    FreeValue(String),
}

/// Why a candidate was rejected. The decisions behind these variants
/// are attribute rules; consumers only translate them into their own
/// errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AttributeValueRejection {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error("Attribute is not active")]
    AttributeNotActive,

    #[error("Attribute option was not found for this attribute")]
    AttributeOptionNotFound,

    #[error("Attribute option is not active")]
    AttributeOptionNotActive,

    #[error("Attribute does not support options")]
    OptionsNotSupported,

    #[error("Attribute requires an option value")]
    OptionRequired,

    #[error("Invalid attribute value for this attribute")]
    InvalidValue,
}
