use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    features::{
        attribute::{
            application::{
                attribute_value_validation::{
                    AttributeValueValidationError, validate_attribute_value,
                },
                ports::AttributeRepository,
            },
            domain::AttributeId,
        },
        product::application::ports::{AttributeCatalog, AttributeCatalogError},
    },
    shared::attribute_values::{AttributeValueCandidate, ValidatedAttributeValue},
};

/// Implements the product-defined `AttributeCatalog` port on the
/// attribute side.
///
/// Chain: product port → this adapter → attribute repository port,
/// with all decisions made by the attribute application's validator.
/// The contract models are shared (`shared::attribute_values`), so
/// this adapter only maps the validator's error channel onto the
/// port's error type — it performs no validation itself.
pub struct AttributeCatalogAdapter {
    attribute_repository: Arc<dyn AttributeRepository>,
}

impl AttributeCatalogAdapter {
    pub fn new(attribute_repository: Arc<dyn AttributeRepository>) -> Self {
        Self {
            attribute_repository,
        }
    }
}

#[async_trait]
impl AttributeCatalog for AttributeCatalogAdapter {
    async fn validate_attribute_value(
        &self,
        attribute_id: AttributeId,
        candidate: AttributeValueCandidate,
    ) -> Result<ValidatedAttributeValue, AttributeCatalogError> {
        validate_attribute_value(self.attribute_repository.as_ref(), attribute_id, candidate)
            .await
            .map_err(|error| match error {
                AttributeValueValidationError::Rejected(rejection) => {
                    AttributeCatalogError::Rejected(rejection)
                }
                AttributeValueValidationError::Unexpected(error) => {
                    AttributeCatalogError::Storage(Box::new(error))
                }
            })
    }
}
