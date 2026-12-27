use async_trait::async_trait;
use thiserror::Error;

use crate::{
    features::category::domain::CategoryId,
    shared::kernel::AttributeId,
};

/// One entry of a category's explicit filter configuration: an
/// attribute shoppers may filter by, at a given display position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryFilterEntry {
    pub attribute_id: AttributeId,
    pub sort_order: i32,
}

#[derive(Debug, Error)]
pub enum CategoryFilterRepositoryError {
    #[error("Category filter was not found")]
    NotFound,

    #[error("Category filter storage error: {0}")]
    Storage(String),
}

/// Persistence for the explicit per-category filter configuration
/// (`category_attribute_filters`). The category owns this
/// configuration; it is never derived from its informational
/// product type association.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait CategoryFilterRepository: Send + Sync {
    /// Lists the category's configured filters ordered by
    /// `sort_order` (then attribute id for determinism).
    async fn list_filters(
        &self,
        category_id: CategoryId,
    ) -> Result<Vec<CategoryFilterEntry>, CategoryFilterRepositoryError>;

    /// Atomically replaces the category's whole filter configuration
    /// with the given entries (callers assign sequential sort orders).
    async fn replace_filters(
        &self,
        category_id: CategoryId,
        filters: Vec<CategoryFilterEntry>,
    ) -> Result<(), CategoryFilterRepositoryError>;

    /// Removes one configured filter. Returns `NotFound` when the
    /// category has no filter for the attribute.
    async fn remove_filter(
        &self,
        category_id: CategoryId,
        attribute_id: AttributeId,
    ) -> Result<(), CategoryFilterRepositoryError>;
}
