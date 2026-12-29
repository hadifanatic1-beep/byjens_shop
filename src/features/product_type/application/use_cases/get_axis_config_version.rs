use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::{
        application::{
            ports::{ProductTypeReadRepository, ProductTypeReadRepositoryError},
            read_models::AxisConfigSnapshot,
        },
        domain::AxisConfigVersionId,
    },
    shared::kernel::ProductTypeId,
};

pub struct GetAxisConfigVersionCommand {
    pub product_type_id: ProductTypeId,
    pub version_id: AxisConfigVersionId,
}

#[derive(Debug, Error)]
pub enum GetAxisConfigVersionError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Axis configuration version was not found")]
    VersionNotFound,

    #[error(transparent)]
    Repository(#[from] ProductTypeReadRepositoryError),
}

pub struct GetAxisConfigVersion {
    repository: Arc<dyn ProductTypeReadRepository>,
}

impl GetAxisConfigVersion {
    pub fn new(repository: Arc<dyn ProductTypeReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: GetAxisConfigVersionCommand,
    ) -> Result<AxisConfigSnapshot, GetAxisConfigVersionError> {
        if self
            .repository
            .find_snapshot(command.product_type_id)
            .await?
            .is_none()
        {
            return Err(GetAxisConfigVersionError::ProductTypeNotFound);
        }

        self.repository
            .find_axis_config_version(command.product_type_id, command.version_id)
            .await?
            .ok_or(GetAxisConfigVersionError::VersionNotFound)
    }
}
