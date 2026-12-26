use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::{
        application::ports::{
            AttributeCatalog, AttributeCatalogError, ProductTypeRepository,
            ProductTypeRepositoryError,
        },
        domain::ProductTypeStatus,
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

pub struct AttachAttributeToProductTypeCommand {
    pub product_type_id: ProductTypeId,
    pub attribute_id: AttributeId,
}

#[derive(Debug, Error)]
pub enum AttachAttributeToProductTypeError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is archived")]
    ProductTypeArchived,

    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error("Failed to load attribute")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

pub struct AttachAttributeToProductType {
    repository: Arc<dyn ProductTypeRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl AttachAttributeToProductType {
    pub fn new(
        repository: Arc<dyn ProductTypeRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            repository,
            attribute_catalog,
        }
    }

    pub async fn execute(
        &self,
        command: AttachAttributeToProductTypeCommand,
    ) -> Result<(), AttachAttributeToProductTypeError> {
        let product_type = self
            .repository
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(AttachAttributeToProductTypeError::ProductTypeNotFound)?;

        if product_type.status() == ProductTypeStatus::Archived {
            return Err(AttachAttributeToProductTypeError::ProductTypeArchived);
        }

        let exists = self
            .attribute_catalog
            .attribute_exists(command.attribute_id)
            .await
            .map_err(AttachAttributeToProductTypeError::AttributeCatalogUnavailable)?;

        if !exists {
            return Err(AttachAttributeToProductTypeError::AttributeNotFound);
        }

        self.repository
            .attach_attribute(command.product_type_id, command.attribute_id)
            .await?;

        Ok(())
    }
}
