use std::sync::Arc;

use chrono::Utc;
use thiserror::Error;

use crate::features::product::{
    application::ports::{ProductRepository, ProductRepositoryError},
    domain::{Product, ProductError, ProductId},
};

pub struct CreateProduct {
    repository: Arc<dyn ProductRepository>,
}

impl CreateProduct {
    pub fn new(repository: Arc<dyn ProductRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: CreateProductCommand,
    ) -> Result<ProductId, CreateProductError> {
        let product = Product::create(
            ProductId::new(),
            command.title_fa,
            command.title_en,
            command.slug,
            command.description,
            Utc::now(),
        )?;

        let id = product.id();

        self.repository.insert(product).await?;

        Ok(id)
    }
}

pub struct CreateProductCommand {
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
}

#[derive(Debug, Error)]
pub enum CreateProductError {
    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Product slug already exists")]
    DuplicateSlug,

    #[error("Unexpected error during product creation: {0}")]
    Unexpected(#[source] ProductRepositoryError),
}

impl From<ProductRepositoryError> for CreateProductError {
    fn from(error: ProductRepositoryError) -> Self {
        match error {
            ProductRepositoryError::DuplicateSlug => Self::DuplicateSlug,
            other => Self::Unexpected(other),
        }
    }
}
