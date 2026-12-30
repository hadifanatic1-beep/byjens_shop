use async_trait::async_trait;
use thiserror::Error;

use crate::shared::kernel::{AttributeId, ProductTypeAxisConfigVersionId, ProductTypeId};

/// One attribute link of a product type, with the semantics the
/// product type assigns to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeAttributeLink {
    pub attribute_id: AttributeId,
    /// Products of this type must carry a value for this attribute.
    /// When the attribute is also a variant axis, the requirement
    /// applies at variant level instead of product level.
    pub is_required: bool,
    /// This attribute distinguishes variants of products of this type.
    pub is_variant_axis: bool,
}

/// A minimal view of a product type, as needed to validate products:
/// whether the type is active, which attributes belong to it with each
/// link's required/axis semantics, and which sealed axis configuration
/// version is currently published for new products.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeSnapshot {
    pub status: ProductTypeStatus,
    pub attributes: Vec<ProductTypeAttributeLink>,
    /// The product type's current published (sealed) axis configuration
    /// version, which a newly created product binds to. `None` when the
    /// product type has never published a version — represented
    /// explicitly, never invented.
    pub current_axis_config_version_id: Option<ProductTypeAxisConfigVersionId>,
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
