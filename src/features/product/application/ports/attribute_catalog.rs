use async_trait::async_trait;
use mockall::automock;
use thiserror::Error;

use crate::{
    features::attribute::domain::AttributeId,
    shared::attribute_values::{
        AttributeValueCandidate, AttributeValueRejection, ValidatedAttributeValue,
    },
};

#[derive(Debug, Error)]
pub enum AttributeCatalogError {
    #[error(transparent)]
    Rejected(#[from] AttributeValueRejection),

    #[error("Failed to load attribute")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Product's outbound port to the attribute feature.
///
/// Product defines this port; the attribute feature implements it on
/// its side (see the attribute infrastructure adapter). All validation
/// rules concerning attributes and their options live behind this
/// port in the attribute feature. The contract models (candidate,
/// validated value, rejection) are shared application models defined
/// once in `shared::attribute_values`, so product depends on neither
/// the `Attribute` aggregate nor the attribute repository port.
#[automock]
#[async_trait]
pub trait AttributeCatalog: Send + Sync {
    async fn validate_attribute_value(
        &self,
        attribute_id: AttributeId,
        candidate: AttributeValueCandidate,
    ) -> Result<ValidatedAttributeValue, AttributeCatalogError>;
}
