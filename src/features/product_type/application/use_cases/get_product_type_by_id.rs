use std::sync::Arc;

use crate::features::product_type::{
    application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
    domain::{ProductType, ProductTypeId},
};

pub struct GetProductTypeById {
    repository: Arc<dyn ProductTypeRepository>,
}

#[derive(Debug, thiserror::Error)]
pub enum GetProductTypeByIdError {
    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

impl GetProductTypeById {
    pub fn new(repository: Arc<dyn ProductTypeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        id: ProductTypeId,
    ) -> Result<Option<ProductType>, GetProductTypeByIdError> {
        Ok(self.repository.find_by_id(id).await?)
    }
}
