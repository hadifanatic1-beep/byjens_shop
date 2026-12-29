use async_trait::async_trait;

use crate::{
    features::product_type::{
        application::{
            dtos::ProductTypeListFilter,
            read_models::{
                AxisConfigSnapshot, AxisConfigVersionSummary, ProductTypeListItem,
                ProductTypeSnapshot,
            },
        },
        domain::AxisConfigVersionId,
    },
    shared::{kernel::ProductTypeId, pagination::PaginatedResult},
};

#[derive(Debug, thiserror::Error)]
pub enum ProductTypeReadRepositoryError {
    #[error("Failed to execute product type read query")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),

    #[error("Invalid product type data stored in database: {0}")]
    InvalidStoredData(String),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ProductTypeReadRepository: Send + Sync {
    async fn list(
        &self,
        filter: ProductTypeListFilter,
    ) -> Result<PaginatedResult<ProductTypeListItem>, ProductTypeReadRepositoryError>;

    /// Loads the snapshot product validation needs for one product
    /// type: its lifecycle status and the attributes attached to it.
    async fn find_snapshot(
        &self,
        id: ProductTypeId,
    ) -> Result<Option<ProductTypeSnapshot>, ProductTypeReadRepositoryError>;

    /// Loads one axis configuration version of a product type,
    /// with its axes in configuration order. Returns `None` when
    /// the version does not exist or belongs to another product
    /// type.
    async fn find_axis_config_version(
        &self,
        product_type_id: ProductTypeId,
        version_id: AxisConfigVersionId,
    ) -> Result<Option<AxisConfigSnapshot>, ProductTypeReadRepositoryError>;

    /// Loads the product type's current (sealed) axis
    /// configuration version — the one its current-version pointer
    /// references. Returns `None` when the product type does not
    /// exist or has never sealed a version.
    async fn find_current_axis_config(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Option<AxisConfigSnapshot>, ProductTypeReadRepositoryError>;

    /// Lists every axis configuration version of a product type
    /// (draft included), ordered by version number ascending.
    /// Returns `None` when the product type does not exist.
    async fn list_axis_config_versions(
        &self,
        product_type_id: ProductTypeId,
    ) -> Result<Option<Vec<AxisConfigVersionSummary>>, ProductTypeReadRepositoryError>;
}
