use std::collections::HashMap;

use async_trait::async_trait;
use thiserror::Error;

use crate::shared::kernel::{AttributeId, AttributeOptionId};

/// Option-level display facts for one storefront filter attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryAttributeOptionDetails {
    pub id: AttributeOptionId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

/// Display facts for one configured category filter attribute,
/// resolved through the storefront (active-only) read contract:
/// the attribute is active and every option listed is active.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeCatalogStatus {
    Draft,
    Active,
    Archived,
}

/// Lifecycle and data-type facts for config-time validation of
/// filter attributes. Only `select` attributes may be configured as
/// category filters (Phase E v1 policy, enforced by the set-filters
/// and seed use cases).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeCatalogSnapshot {
    pub status: AttributeCatalogStatus,
    pub data_type: String,
}

#[derive(Debug, Error)]
pub enum AttributeCatalogError {
    #[error("Attribute storage error: {0}")]
    Storage(String),

    #[error("Invalid attribute response")]
    InvalidResponse,
}

/// Category's outbound port to the attribute feature's read side.
///
/// Two deliberately separate contracts:
/// - `attribute_snapshots` for configuration-time validation
///   (existence + lifecycle status), and
/// - `active_attribute_details` for storefront rendering (active
///   attributes and active options only).
///
/// Historical/admin reads (`find_details_by_ids` in the attribute
/// feature) are a different contract and are not reused here.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait AttributeCatalog: Send + Sync {
    async fn attribute_snapshots(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeCatalogSnapshot>, AttributeCatalogError>;

    /// Loads storefront details for the given attributes. Attributes
    /// that do not exist or are not active are absent from the result,
    /// and only active options are included.
    async fn active_attribute_details(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, CategoryAttributeDetails>, AttributeCatalogError>;
}
