use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::{
        application::ports::{
            AxisConfigRepository, AxisConfigRepositoryError, ProductTypeRepository,
            ProductTypeRepositoryError,
        },
        domain::{AxisConfigVersionId, ProductTypeStatus},
    },
    shared::kernel::{AttributeId, ProductTypeId},
};

pub struct RemoveAxisFromAxisConfigCommand {
    pub product_type_id: ProductTypeId,
    pub version_id: AxisConfigVersionId,
    pub attribute_id: AttributeId,
}

#[derive(Debug, Error)]
pub enum RemoveAxisFromAxisConfigError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is archived")]
    ProductTypeArchived,

    #[error(transparent)]
    ProductTypeRepository(#[from] ProductTypeRepositoryError),

    #[error(transparent)]
    AxisConfigRepository(#[from] AxisConfigRepositoryError),
}

pub struct RemoveAxisFromAxisConfig {
    product_types: Arc<dyn ProductTypeRepository>,
    axis_configs: Arc<dyn AxisConfigRepository>,
}

impl RemoveAxisFromAxisConfig {
    pub fn new(
        product_types: Arc<dyn ProductTypeRepository>,
        axis_configs: Arc<dyn AxisConfigRepository>,
    ) -> Self {
        Self {
            product_types,
            axis_configs,
        }
    }

    pub async fn execute(
        &self,
        command: RemoveAxisFromAxisConfigCommand,
    ) -> Result<(), RemoveAxisFromAxisConfigError> {
        let product_type = self
            .product_types
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(RemoveAxisFromAxisConfigError::ProductTypeNotFound)?;

        if product_type.status() == ProductTypeStatus::Archived {
            return Err(RemoveAxisFromAxisConfigError::ProductTypeArchived);
        }

        self.axis_configs
            .remove_axis(
                command.product_type_id,
                command.version_id,
                command.attribute_id,
            )
            .await?;

        Ok(())
    }
}
