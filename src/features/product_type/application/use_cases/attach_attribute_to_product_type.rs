use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::{
        application::ports::{
            AttributeCatalog, AttributeCatalogError, AttributeCatalogStatus, ProductTypeRepository,
            ProductTypeRepositoryError, ProductVariantCatalog,
        },
        domain::ProductTypeStatus,
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

pub struct AttachAttributeToProductTypeCommand {
    pub product_type_id: ProductTypeId,
    pub attribute_id: AttributeId,
    pub is_required: bool,
    pub is_variant_axis: bool,
}

#[derive(Debug, Error)]
pub enum AttachAttributeToProductTypeError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is archived")]
    ProductTypeArchived,

    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error("Attribute is archived")]
    AttributeArchived,

    #[error("Only select attributes can be variant axes")]
    VariantAxisRequiresSelectAttribute,

    #[error("Failed to load attribute")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

pub struct AttachAttributeToProductType {
    repository: Arc<dyn ProductTypeRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
    variant_guard: Arc<dyn ProductVariantCatalog>,
}

impl AttachAttributeToProductType {
    pub fn new(
        repository: Arc<dyn ProductTypeRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        variant_guard: Arc<dyn ProductVariantCatalog>,
    ) -> Self {
        Self {
            repository,
            attribute_catalog,
            variant_guard,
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

        let attribute = self
            .attribute_catalog
            .attribute_snapshot(command.attribute_id)
            .await
            .map_err(AttachAttributeToProductTypeError::AttributeCatalogUnavailable)?
            .ok_or(AttachAttributeToProductTypeError::AttributeNotFound)?;

        if attribute.status == AttributeCatalogStatus::Archived {
            return Err(AttachAttributeToProductTypeError::AttributeArchived);
        }

        if command.is_variant_axis && attribute.data_type != "select" {
            return Err(AttachAttributeToProductTypeError::VariantAxisRequiresSelectAttribute);
        }

        self.repository
            .attach_attribute(
                command.product_type_id,
                command.attribute_id,
                command.is_required,
                command.is_variant_axis,
                Arc::clone(&self.variant_guard),
            )
            .await?;

        Ok(())
    }
}
