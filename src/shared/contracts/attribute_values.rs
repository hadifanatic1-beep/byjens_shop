use thiserror::Error;

use crate::features::attribute::domain::AttributeOptionId;

/// Shared application models for attribute-value validation.
///
/// These types are the contract between the product-defined
/// `AttributeCatalog` port and the attribute feature that implements
/// it. They are defined once here, in the shared kernel, so neither
/// feature's application layer depends on the other feature's
/// application layer: product depends on this contract, and the
/// attribute side answers through it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValueCandidate {
    Option(AttributeOptionId),
    FreeValue(String),
}

/// A value that passed validation, in normalized form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedAttributeValue {
    Option(AttributeOptionId),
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
