use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::{
        application::ports::{
            ProductTypeRepository, ProductTypeRepositoryError, ProductVariantCatalog,
        },
        domain::ProductTypeStatus,
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

pub struct DetachAttributeFromProductTypeCommand {
    pub product_type_id: ProductTypeId,
    pub attribute_id: AttributeId,
}

#[derive(Debug, Error)]
pub enum DetachAttributeFromProductTypeError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is archived")]
    ProductTypeArchived,

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

pub struct DetachAttributeFromProductType {
    repository: Arc<dyn ProductTypeRepository>,
    variant_guard: Arc<dyn ProductVariantCatalog>,
}

impl DetachAttributeFromProductType {
    pub fn new(
        repository: Arc<dyn ProductTypeRepository>,
        variant_guard: Arc<dyn ProductVariantCatalog>,
    ) -> Self {
        Self {
            repository,
            variant_guard,
        }
    }

    pub async fn execute(
        &self,
        command: DetachAttributeFromProductTypeCommand,
    ) -> Result<(), DetachAttributeFromProductTypeError> {
        let product_type = self
            .repository
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(DetachAttributeFromProductTypeError::ProductTypeNotFound)?;

        if product_type.status() == ProductTypeStatus::Archived {
            return Err(DetachAttributeFromProductTypeError::ProductTypeArchived);
        }

        self.repository
            .detach_attribute(
                command.product_type_id,
                command.attribute_id,
                Arc::clone(&self.variant_guard),
            )
            .await?;

        Ok(())
    }
}
