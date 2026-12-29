use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product_type::application::{
        ports::{ProductTypeReadRepository, ProductTypeReadRepositoryError},
        read_models::AxisConfigVersionSummary,
    },
    shared::kernel::ProductTypeId,
};

#[derive(Debug, Error)]
pub enum ListAxisConfigVersionsError {
    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error(transparent)]
    Repository(#[from] ProductTypeReadRepositoryError),
}

pub struct ListAxisConfigVersions {
    repository: Arc<dyn ProductTypeReadRepository>,
}

impl ListAxisConfigVersions {
    pub fn new(repository: Arc<dyn ProductTypeReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<AxisConfigVersionSummary>, ListAxisConfigVersionsError> {
        self.repository
            .list_axis_config_versions(product_type_id)
            .await?
            .ok_or(ListAxisConfigVersionsError::ProductTypeNotFound)
    }
}
