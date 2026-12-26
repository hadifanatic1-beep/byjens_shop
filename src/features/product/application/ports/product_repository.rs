use async_trait::async_trait;
use thiserror::Error;

use crate::{
    features::product::{
        application::dtos::ProductListFilter,
        domain::{Product, ProductId, ProductSlug},
    },
    shared::pagination::PaginatedResult,
};

#[derive(Debug, Error)]
pub enum ProductRepositoryError {
    #[error("A product with the same slug already exists")]
    DuplicateSlug,

    #[error("Product not found")]
    NotFound,

    #[error("Product was modified concurrently")]
    Conflict,

    #[error("Product category not found")]
    CategoryNotFound,

    #[error("Product type not found")]
    ProductTypeNotFound,

    #[error("Invalid product data stored in database: {0}")]
    InvalidStoredData(String),

    #[error("Product storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ProductRepository: Send + Sync {
    async fn insert(&self, product: Product) -> Result<(), ProductRepositoryError>;

    async fn find_by_id(&self, id: ProductId) -> Result<Option<Product>, ProductRepositoryError>;

    async fn find_by_slug(
        &self,
        slug: &ProductSlug,
    ) -> Result<Option<Product>, ProductRepositoryError>;

    async fn update(&self, product: Product) -> Result<Product, ProductRepositoryError>;

    async fn delete(&self, id: ProductId) -> Result<(), ProductRepositoryError>;

    async fn list(
        &self,
        filter: ProductListFilter,
    ) -> Result<PaginatedResult<Product>, ProductRepositoryError>;
}
