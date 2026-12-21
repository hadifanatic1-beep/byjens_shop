use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::ports::{ProductRepository, ProductRepositoryError},
    domain::{Product, ProductId},
};

pub struct GetProductById {
    repository: Arc<dyn ProductRepository>,
}

impl GetProductById {
    pub fn new(repository: Arc<dyn ProductRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(&self, id: ProductId) -> Result<Option<Product>, GetProductByIdError> {
        self.repository
            .find_by_id(id)
            .await
            .map_err(GetProductByIdError::Unexpected)
    }
}

#[derive(Debug, Error)]
pub enum GetProductByIdError {
    #[error("Unexpected error while retrieving product")]
    Unexpected(#[source] ProductRepositoryError),
}
