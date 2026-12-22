use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    features::{
        attribute::{
            application::{
                attribute_value_validation::validate_attribute_value,
                ports::AttributeReadRepository,
            },
            domain::AttributeId,
        },
        product::application::ports::{AttributeCatalog, AttributeCatalogError},
    },
    shared::contracts::{AttributeValueCandidate, ValidatedAttributeValue},
};

/// Implements the product-defined `AttributeCatalog` port on the
/// attribute side.
///
/// Chain: product port → this adapter → attribute read port. The
/// adapter loads the validation snapshot through attribute's reader
/// (never the write-side aggregate passed through the write
/// repository) and delegates every decision to the attribute
/// application's validator.
pub struct AttributeCatalogAdapter {
    attribute_read_repository: Arc<dyn AttributeReadRepository>,
}

impl AttributeCatalogAdapter {
    pub fn new(attribute_read_repository: Arc<dyn AttributeReadRepository>) -> Self {
        Self {
            attribute_read_repository,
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
        let snapshot = self
            .attribute_read_repository
            .find_validation_snapshot(attribute_id)
            .await
            .map_err(|error| AttributeCatalogError::Storage(Box::new(error)))?;

        validate_attribute_value(snapshot.as_ref(), candidate)
            .map_err(AttributeCatalogError::Rejected)
    }
}
