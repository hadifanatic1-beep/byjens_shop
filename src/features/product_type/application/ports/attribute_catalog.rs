use std::collections::HashMap;

use async_trait::async_trait;
use thiserror::Error;

use crate::shared::kernel::AttributeId;

/// Display details for one attribute, as needed to describe the
/// attributes attached to a product type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeCatalogDetails {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
}

#[derive(Debug, Error)]
pub enum AttributeCatalogError {
    #[error("Failed to load attribute")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),

    #[error("Attribute catalog returned an invalid response")]
    InvalidResponse,
}

/// Product type's outbound port to the attribute feature.
///
/// Product type references attributes by id in its link table; this
/// port is the only way it learns whether an attribute exists and
/// how to display it. The adapter lives in
/// `integrations::product_type_attribute`.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait AttributeCatalog: Send + Sync {
    async fn attribute_exists(
        &self,
        attribute_id: AttributeId,
    ) -> Result<bool, AttributeCatalogError>;

    /// Loads display details for the given attributes. Attributes
    /// that no longer exist are absent from the result.
    async fn attribute_details(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeCatalogDetails>, AttributeCatalogError>;
}
