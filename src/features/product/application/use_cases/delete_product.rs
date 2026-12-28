use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::ports::{ProductRepository, ProductRepositoryError},
    domain::ProductId,
};

pub struct DeleteProduct {
    repository: Arc<dyn ProductRepository>,
}

impl DeleteProduct {
    pub fn new(repository: Arc<dyn ProductRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(&self, id: ProductId) -> Result<(), DeleteProductError> {
        self.repository
            .delete(id)
            .await
            .map_err(DeleteProductError::from)
    }
}

#[derive(Debug, Error)]
pub enum DeleteProductError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Product has stock and cannot be deleted")]
    ProductHasStock,

    #[error("Unexpected error during product deletion")]
    Unexpected(#[source] ProductRepositoryError),
}

impl From<ProductRepositoryError> for DeleteProductError {
    fn from(error: ProductRepositoryError) -> Self {
        match error {
            ProductRepositoryError::NotFound => Self::ProductNotFound,
            ProductRepositoryError::ProductHasStock => Self::ProductHasStock,
            other => Self::Unexpected(other),
        }
    }
}
