use async_trait::async_trait;
use thiserror::Error;

use crate::{
    features::product::{
        application::dtos::ProductListFilter,
        domain::{Product, ProductId, ProductSlug},
    },
    shared::{kernel::AttributeId, pagination::PaginatedResult},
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

    #[error(
        "Product has variants; product-level price, stock, currency, and axis values are locked"
    )]
    ProductIsVariable,

    #[error("Product has stock and cannot be deleted")]
    ProductHasStock,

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

    /// Updates a product under its row lock. `variant_axis_ids` is
    /// the product type's current variant-axis attribute set; when
    /// the product has variants, product-level price/stock/currency
    /// changes and product-level values for those axes are rejected
    /// with `ProductIsVariable` under the lock.
    async fn update(
        &self,
        product: Product,
        variant_axis_ids: &[AttributeId],
    ) -> Result<Product, ProductRepositoryError>;

    async fn delete(&self, id: ProductId) -> Result<(), ProductRepositoryError>;

    async fn list(
        &self,
        filter: ProductListFilter,
    ) -> Result<PaginatedResult<Product>, ProductRepositoryError>;
}
