use std::sync::Arc;

use thiserror::Error;

use crate::features::product_type::{
    application::ports::{ProductTypeRepository, ProductTypeRepositoryError},
    domain::{ProductType, ProductTypeCode},
};

#[derive(Debug, Error)]
pub enum GetProductTypeByCodeError {
    #[error("Product type was not found")]
    NotFound,

    #[error(transparent)]
    Repository(#[from] ProductTypeRepositoryError),
}

pub struct GetProductTypeByCode {
    repository: Arc<dyn ProductTypeRepository>,
}

impl GetProductTypeByCode {
    pub fn new(repository: Arc<dyn ProductTypeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        code: ProductTypeCode,
    ) -> Result<ProductType, GetProductTypeByCodeError> {
        self.repository
            .find_by_code(&code)
            .await?
            .ok_or(GetProductTypeByCodeError::NotFound)
    }
}
