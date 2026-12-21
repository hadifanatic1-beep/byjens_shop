use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::ports::{ProductRepository, ProductRepositoryError},
    domain::{Product, ProductSlug},
};

pub struct GetProductBySlug {
    repository: Arc<dyn ProductRepository>,
}

impl GetProductBySlug {
    pub fn new(repository: Arc<dyn ProductRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        slug: ProductSlug,
    ) -> Result<Option<Product>, GetProductBySlugError> {
        self.repository
            .find_by_slug(&slug)
            .await
            .map_err(GetProductBySlugError::Unexpected)
    }
}

#[derive(Debug, Error)]
pub enum GetProductBySlugError {
    #[error("Unexpected error while retrieving product")]
    Unexpected(#[source] ProductRepositoryError),
}
