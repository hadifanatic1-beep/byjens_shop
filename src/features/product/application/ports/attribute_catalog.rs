use async_trait::async_trait;
use mockall::automock;
use thiserror::Error;

use crate::features::attribute::domain::{AttributeId, AttributeOptionId};

/// A value offered for an attribute, before validation.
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

/// Why the providing feature rejected a candidate. The vocabulary is
/// part of this port's contract; the decisions themselves are made (and
/// the errors produced) by the attribute feature.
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

#[derive(Debug, Error)]
pub enum AttributeCatalogError {
    #[error(transparent)]
    Rejected(#[from] AttributeValueRejection),

    #[error("Failed to load attribute")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Product's outbound port to the attribute feature.
///
/// Product defines this port and depends only on it: all validation
/// rules concerning attributes and their options live behind this port
/// in the attribute feature. Product never sees the `Attribute`
/// aggregate or the attribute feature's repository port.
#[automock]
#[async_trait]
pub trait AttributeCatalog: Send + Sync {
    async fn validate_attribute_value(
        &self,
        attribute_id: AttributeId,
        candidate: AttributeValueCandidate,
    ) -> Result<ValidatedAttributeValue, AttributeCatalogError>;
}
