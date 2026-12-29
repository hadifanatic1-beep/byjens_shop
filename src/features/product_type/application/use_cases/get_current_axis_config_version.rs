use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::application::{
        ports::{ProductTypeReadRepository, ProductTypeReadRepositoryError},
        read_models::AxisConfigSnapshot,
    },
    shared::kernel::ProductTypeId,
};

#[derive(Debug, Error)]
pub enum GetCurrentAxisConfigVersionError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type has no current axis configuration version")]
    NoCurrentVersion,

    #[error(transparent)]
    Repository(#[from] ProductTypeReadRepositoryError),
}

pub struct GetCurrentAxisConfigVersion {
    repository: Arc<dyn ProductTypeReadRepository>,
}

impl GetCurrentAxisConfigVersion {
    pub fn new(repository: Arc<dyn ProductTypeReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<AxisConfigSnapshot, GetCurrentAxisConfigVersionError> {
        if self
            .repository
            .find_snapshot(product_type_id)
            .await?
            .is_none()
        {
            return Err(GetCurrentAxisConfigVersionError::ProductTypeNotFound);
        }

        self.repository
            .find_current_axis_config(product_type_id)
            .await?
            .ok_or(GetCurrentAxisConfigVersionError::NoCurrentVersion)
    }
}
