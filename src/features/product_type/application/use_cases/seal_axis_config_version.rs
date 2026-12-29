use std::sync::Arc;

use chrono::Utc;
use thiserror::Error;

use crate::{
    features::product_type::{
        application::{
            ports::{
                AxisConfigRepository, AxisConfigRepositoryError, ProductTypeRepository,
                ProductTypeRepositoryError,
            },
            read_models::AxisConfigSnapshot,
        },
        domain::{AxisConfig, AxisConfigVersionId},
    },
    shared::kernel::ProductTypeId,
};

pub struct SealAxisConfigVersionCommand {
    pub product_type_id: ProductTypeId,
    pub version_id: AxisConfigVersionId,
}

#[derive(Debug, Error)]
pub enum SealAxisConfigVersionError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error(transparent)]
    ProductTypeRepository(#[from] ProductTypeRepositoryError),

    #[error(transparent)]
    AxisConfigRepository(#[from] AxisConfigRepositoryError),
}

pub struct SealAxisConfigVersion {
    product_types: Arc<dyn ProductTypeRepository>,
    axis_configs: Arc<dyn AxisConfigRepository>,
}

impl SealAxisConfigVersion {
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
        command: SealAxisConfigVersionCommand,
    ) -> Result<AxisConfigSnapshot, SealAxisConfigVersionError> {
        self.product_types
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(SealAxisConfigVersionError::ProductTypeNotFound)?;

        let sealed = self
            .axis_configs
            .seal_and_publish(command.product_type_id, command.version_id, Utc::now())
            .await?;

        Ok(snapshot_of(&sealed))
    }
}

fn snapshot_of(config: &AxisConfig) -> AxisConfigSnapshot {
    AxisConfigSnapshot {
        version_id: config.id(),
        product_type_id: config.product_type_id(),
        version_no: config.version_no(),
        status: config.status(),
        attribute_ids: config.axes().to_vec(),
        created_at: config.created_at(),
        sealed_at: config.sealed_at(),
    }
}
