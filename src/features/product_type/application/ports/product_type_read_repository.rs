use async_trait::async_trait;

use crate::{
    features::product_type::application::{
        dtos::ProductTypeListFilter,
        read_models::{ProductTypeListItem, ProductTypeSnapshot},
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
}
