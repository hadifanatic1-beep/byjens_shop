use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::{
        application::ports::{
            AttributeCatalog, AttributeCatalogError, AxisConfigRepository,
            AxisConfigRepositoryError, ProductTypeRepository, ProductTypeRepositoryError,
        },
        domain::{AxisConfigVersionId, ProductTypeStatus},
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

pub struct AddAxisToAxisConfigCommand {
    pub product_type_id: ProductTypeId,
    pub version_id: AxisConfigVersionId,
    pub attribute_id: AttributeId,
}

#[derive(Debug, Error)]
pub enum AddAxisToAxisConfigError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is archived")]
    ProductTypeArchived,

    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error("Only select attributes can be variant axes")]
    AxisAttributeNotSelect,

    #[error("Failed to load attribute")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),

    #[error(transparent)]
    ProductTypeRepository(#[from] ProductTypeRepositoryError),

    #[error(transparent)]
    AxisConfigRepository(#[from] AxisConfigRepositoryError),
}

pub struct AddAxisToAxisConfig {
    product_types: Arc<dyn ProductTypeRepository>,
    axis_configs: Arc<dyn AxisConfigRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl AddAxisToAxisConfig {
    pub fn new(
        product_types: Arc<dyn ProductTypeRepository>,
        axis_configs: Arc<dyn AxisConfigRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            product_types,
            axis_configs,
            attribute_catalog,
        }
    }

    pub async fn execute(
        &self,
        command: AddAxisToAxisConfigCommand,
    ) -> Result<(), AddAxisToAxisConfigError> {
        let product_type = self
            .product_types
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(AddAxisToAxisConfigError::ProductTypeNotFound)?;

        if product_type.status() == ProductTypeStatus::Archived {
            return Err(AddAxisToAxisConfigError::ProductTypeArchived);
        }

        // Pre-validated here for a friendly error; the repository
        // re-checks link existence under lock, and sealing
        // revalidates select-ness (and active-ness) against the
        // locked attribute rows.
        let attribute = self
            .attribute_catalog
            .attribute_snapshot(command.attribute_id)
            .await
            .map_err(AddAxisToAxisConfigError::AttributeCatalogUnavailable)?
            .ok_or(AddAxisToAxisConfigError::AttributeNotFound)?;

        if attribute.data_type != "select" {
            return Err(AddAxisToAxisConfigError::AxisAttributeNotSelect);
        }

        self.axis_configs
            .add_axis(
                command.product_type_id,
                command.version_id,
                command.attribute_id,
            )
            .await?;

        Ok(())
    }
}
