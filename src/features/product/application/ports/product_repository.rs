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

    /// Raised by `insert` when the product type row locked inside
    /// the creation transaction is no longer active.
    #[error("Product type is not active")]
    ProductTypeNotActive,

    /// Raised by `insert` when the product type has no published
    /// (sealed) axis configuration version to bind the product to.
    #[error("Product type has no published axis configuration version")]
    ProductTypeAxisConfigNotPublished,

    /// Raised by `insert` when the axis configuration version the
    /// product was built with is no longer the product type's current
    /// published version (another version was sealed in between), or
    /// the version is not a sealed version of the product's own type.
    #[error("Product type axis configuration changed during product creation")]
    ProductTypeAxisConfigChanged,

    /// Raised by `insert` when the locked product type requires a
    /// product-level attribute the new product does not carry.
    #[error("Required attributes are missing for this product type")]
    RequiredAttributesMissing,

    /// Raised when a (new or changed) attribute value references an
    /// attribute that is not linked to the product's type under the
    /// locks held by the writing transaction.
    #[error("Attribute is not allowed for this product type")]
    AttributeNotAllowedForProductType,

    /// Raised when a (new or changed) attribute value references an
    /// attribute that no longer exists.
    #[error("Attribute was not found")]
    AttributeNotFound,

    /// Raised when a (new or changed) attribute value references an
    /// attribute that is not active under its row lock.
    #[error("Attribute is not active")]
    AttributeNotActive,

    /// Raised when a (new or changed) attribute value references an
    /// option that does not exist for that attribute.
    #[error("Attribute option was not found for this attribute")]
    AttributeOptionNotFound,

    /// Raised when a (new or changed) attribute value references an
    /// inactive option.
    #[error("Attribute option is not active")]
    AttributeOptionNotActive,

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

    /// Updates a product under its row lock, taking the product
    /// type row lock first (the established lock order). `variant_axis_ids` is
    /// the product type's current variant-axis attribute set; when
    /// the product has variants, product-level price/stock/currency
    /// changes and product-level values for those axes are rejected
    /// with `ProductIsVariable` under the lock. Attribute values
    /// that are new or changed relative to the stored rows are
    /// revalidated (link membership, attribute/option lifecycle)
    /// under their row locks; unchanged historical values are
    /// rewritten as-is.
    /// Applies the update inside a transaction that locks the
    /// product type row, then the product row (the same order
    /// variant creation takes). Returns the updated product
    /// together with whether it has variants — computed inside
    /// the transaction, on the transaction's connection, after
    /// the product row lock is held. Variant creation and
    /// deletion serialize on that same product row lock, so no
    /// variant can appear or disappear between the check and
    /// the commit: the flag is authoritative for `ProductMode`
    /// at this update's serialization (linearization) point,
    /// which is what mutation responses must report even when
    /// post-commit variant enrichment then fails.
    async fn update(
        &self,
        product: Product,
        variant_axis_ids: &[AttributeId],
    ) -> Result<(Product, bool), ProductRepositoryError>;

    async fn delete(&self, id: ProductId) -> Result<(), ProductRepositoryError>;

    async fn list(
        &self,
        filter: ProductListFilter,
    ) -> Result<PaginatedResult<Product>, ProductRepositoryError>;
}
