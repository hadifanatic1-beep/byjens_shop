use async_trait::async_trait;
use thiserror::Error;

use crate::shared::kernel::{AttributeId, ProductTypeId};

#[derive(Debug, Error)]
pub enum ProductTypeCatalogError {
    #[error("Product type storage error: {0}")]
    Storage(String),

    #[error("Invalid product type response")]
    InvalidResponse,
}

/// Outbound port to the product type feature.
///
/// A category may be associated with a product type; the association
/// is informational only. This port therefore only answers existence
/// and link-list questions: it never determines storefront filters.
/// Categories own their filter configuration explicitly (see
/// `CategoryFilterRepository`); the link list is used solely by the
/// one-time seed-from-product-type convenience operation.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ProductTypeCatalog: Send + Sync {
    async fn product_type_exists(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<bool, ProductTypeCatalogError>;

    /// Attribute ids currently linked to the product type, in link
    /// order. Empty when the product type does not exist.
    async fn product_type_attribute_ids(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<AttributeId>, ProductTypeCatalogError>;
}
