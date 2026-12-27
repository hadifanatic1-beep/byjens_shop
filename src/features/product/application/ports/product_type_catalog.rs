use async_trait::async_trait;
use thiserror::Error;

use crate::shared::kernel::{AttributeId, ProductTypeId};

/// A minimal view of a product type, as needed to validate products:
/// whether the type is active and which attributes belong to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeSnapshot {
    pub status: ProductTypeStatus,
    pub attribute_ids: Vec<AttributeId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductTypeStatus {
    Draft,
    Active,
    Archived,
}

impl ProductTypeStatus {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Active)
    }
}

#[derive(Debug, Error)]
pub enum ProductTypeCatalogError {
    #[error("Product type storage error: {0}")]
    Storage(String),

    #[error("Invalid product type response")]
    InvalidResponse,
}

/// Outbound port to the product type feature. Products depend on
/// this port only, never on product type internals.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ProductTypeCatalog: Send + Sync {
    async fn product_type_snapshot(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Option<ProductTypeSnapshot>, ProductTypeCatalogError>;
}
