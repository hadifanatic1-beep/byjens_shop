use async_trait::async_trait;
use thiserror::Error;

use crate::shared::kernel::ProductTypeId;

#[derive(Debug, Error)]
pub enum ProductVariantCatalogError {
    #[error("Product variant storage error: {0}")]
    Storage(String),

    #[error("Invalid product variant response")]
    InvalidResponse,
}

/// ProductType's outbound port to the product feature's variant
/// store: answers whether any product of a type already has
/// variants. Used to guard variant-axis configuration changes
/// (Phase D, D-D): the axis set of a product type with existing
/// variants must not change.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ProductVariantCatalog: Send + Sync {
    async fn has_variants_for_product_type(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<bool, ProductVariantCatalogError>;
}
