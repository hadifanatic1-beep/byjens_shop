use std::collections::HashMap;

use async_trait::async_trait;
use thiserror::Error;

use crate::shared::kernel::{AttributeId, AttributeOptionId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeValueCandidate {
    OptionValue(AttributeOptionId),
    FreeValue(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedAttributeValue {
    OptionValue(AttributeOptionId),
    FreeValue(String),
}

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
    #[error("Multi-select attributes are not operationally supported")]
    MultiSelectNotSupported,
    #[error("Attribute requires an option value")]
    OptionRequired,
    #[error("Invalid attribute value for this attribute")]
    InvalidValue,
}

/// Display details for one attribute option, as needed to render a
/// stored product attribute value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeCatalogOptionDetails {
    pub id: AttributeOptionId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

/// Display details for one attribute: its code, titles, data type,
/// unit, and options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeCatalogDetails {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub options: Vec<AttributeCatalogOptionDetails>,
}

#[derive(Debug, Error)]
pub enum AttributeCatalogError {
    #[error(transparent)]
    Rejected(#[from] AttributeValueRejection),

    #[error("Failed to load attribute")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),

    #[error("Attribute catalog returned an invalid response")]
    InvalidResponse,
}

/// Product's outbound port to the attribute feature.
///
/// Product owns this outbound port and its consumer-facing value contract.
/// The adapter at `integrations::product_attribute` translates it to
/// Attribute's application capability. Attribute rules stay in Attribute;
/// Product depends on neither its aggregate nor its repository port.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait AttributeCatalog: Send + Sync {
    async fn validate_attribute_value(
        &self,
        attribute_id: AttributeId,
        candidate: AttributeValueCandidate,
    ) -> Result<ValidatedAttributeValue, AttributeCatalogError>;

    async fn validate_attribute_values(
        &self,
        candidates: Vec<(AttributeId, AttributeValueCandidate)>,
    ) -> Result<Vec<Result<ValidatedAttributeValue, AttributeValueRejection>>, AttributeCatalogError>;

    /// Loads display details for the given attributes so product
    /// responses can embed attribute and option information next to
    /// stored values. Attributes that no longer exist are absent from
    /// the result.
    async fn attribute_details(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeCatalogDetails>, AttributeCatalogError>;
}
