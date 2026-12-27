use async_trait::async_trait;
use thiserror::Error;

use crate::shared::kernel::{AttributeId, AttributeOptionId, ProductTypeId};

/// Option-level display facts for one attribute option, as exposed
/// through a product type's linked attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryAttributeOptionDetails {
    pub id: AttributeOptionId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

/// Display facts for one attribute linked to a product type.
///
/// Owned by the category feature: the presentation layer renders
/// these as the filterable attributes of a category without knowing
/// where they were loaded from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryAttributeDetails {
    pub attribute_id: AttributeId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub options: Vec<CategoryAttributeOptionDetails>,
}

#[derive(Debug, Error)]
pub enum ProductTypeCatalogError {
    #[error("Product type storage error: {0}")]
    Storage(String),

    #[error("Invalid product type response")]
    InvalidResponse,
}

/// Outbound port to the product type (and attribute) features.
///
/// A category may be associated with a product type; the association
/// is informational and tells clients which attributes products in
/// the category are expected to carry. Categories depend on this
/// port only, never on product type or attribute internals.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ProductTypeCatalog: Send + Sync {
    async fn product_type_exists(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<bool, ProductTypeCatalogError>;

    /// The attributes linked to the product type, resolved to
    /// display details. Returns an empty list when the product type
    /// does not exist.
    async fn list_product_type_attributes(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Vec<CategoryAttributeDetails>, ProductTypeCatalogError>;
}
