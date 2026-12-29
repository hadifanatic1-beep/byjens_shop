use std::sync::Arc;

use async_trait::async_trait;
use thiserror::Error;

use crate::features::product::{
    application::ports::ProductTypeCatalog,
    domain::{ProductId, ProductVariant, ProductVariantId},
};
use crate::shared::kernel::ProductTypeId;

#[derive(Debug, Error)]
pub enum ProductVariantRepositoryError {
    #[error("Product variant not found")]
    NotFound,

    #[error("Product variant was modified concurrently")]
    Conflict,

    #[error("A variant with this combination already exists for the product")]
    DuplicateCombination,

    #[error("A variant with this SKU already exists")]
    DuplicateSku,

    #[error("Variant has stock and cannot be deleted")]
    VariantHasStock,

    #[error("Product has stock and cannot become variable")]
    ProductHasStock,

    #[error("Product type is not active")]
    ProductTypeNotActive,

    #[error("Product still has product-level values for variant axis attributes")]
    ProductHasAxisValues,

    #[error("Variant axes changed")]
    VariantAxesChanged,

    /// Raised by `insert` when a combination attribute no longer
    /// exists under its row lock.
    #[error("Attribute was not found")]
    AttributeNotFound,

    /// Raised by `insert` when a combination attribute is not
    /// active under its row lock.
    #[error("Attribute is not active")]
    AttributeNotActive,

    /// Raised by `insert` when a combination option does not exist
    /// for its attribute.
    #[error("Attribute option was not found for this attribute")]
    AttributeOptionNotFound,

    /// Raised by `insert` when a combination option is inactive.
    #[error("Attribute option is not active")]
    AttributeOptionNotActive,

    #[error("Invalid product variant data stored in database: {0}")]
    InvalidStoredData(String),

    #[error("Product variant storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Persistence for product variants. `insert` is the coordinated
/// write: it locks the product type row, then the product row,
/// rechecks type status and axis configuration from rows read on
/// the transaction's own connection, rechecks that the product
/// holds no product-level axis values, and locks every combination
/// attribute row to revalidate attribute/option lifecycle — all
/// inside one transaction, with no second pool checkout.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ProductVariantRepository: Send + Sync {
    async fn insert(
        &self,
        variant: ProductVariant,
    ) -> Result<(), ProductVariantRepositoryError>;

    async fn update(
        &self,
        variant: ProductVariant,
    ) -> Result<ProductVariant, ProductVariantRepositoryError>;

    async fn delete(
        &self,
        product_id: ProductId,
        variant_id: ProductVariantId,
    ) -> Result<(), ProductVariantRepositoryError>;

    async fn find_by_id(
        &self,
        product_id: ProductId,
        variant_id: ProductVariantId,
    ) -> Result<Option<ProductVariant>, ProductVariantRepositoryError>;

    async fn list_by_product(
        &self,
        product_id: ProductId,
    ) -> Result<Vec<ProductVariant>, ProductVariantRepositoryError>;

    async fn list_by_products(
        &self,
        product_ids: &[ProductId],
    ) -> Result<Vec<ProductVariant>, ProductVariantRepositoryError>;

    async fn has_variants(
        &self,
        product_id: ProductId,
    ) -> Result<bool, ProductVariantRepositoryError>;

    async fn has_variants_for_product_type(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<bool, ProductVariantRepositoryError>;
}
