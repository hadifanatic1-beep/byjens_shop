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
        domain::{AxisConfig, ProductTypeStatus},
    },
    shared::kernel::ProductTypeId,
};

pub struct CreateAxisConfigDraftCommand {
    pub product_type_id: ProductTypeId,
}

#[derive(Debug, Error)]
pub enum CreateAxisConfigDraftError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is archived")]
    ProductTypeArchived,

    #[error(transparent)]
    ProductTypeRepository(#[from] ProductTypeRepositoryError),

    #[error(transparent)]
    AxisConfigRepository(#[from] AxisConfigRepositoryError),
}

pub struct CreateAxisConfigDraft {
    product_types: Arc<dyn ProductTypeRepository>,
    axis_configs: Arc<dyn AxisConfigRepository>,
}

impl CreateAxisConfigDraft {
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
        command: CreateAxisConfigDraftCommand,
    ) -> Result<AxisConfigSnapshot, CreateAxisConfigDraftError> {
        let product_type = self
            .product_types
            .find_by_id(command.product_type_id)
            .await?
            .ok_or(CreateAxisConfigDraftError::ProductTypeNotFound)?;

        if product_type.status() == ProductTypeStatus::Archived {
            return Err(CreateAxisConfigDraftError::ProductTypeArchived);
        }

        let draft = self
            .axis_configs
            .create_draft(command.product_type_id, Utc::now())
            .await?;

        Ok(snapshot_of(&draft))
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
