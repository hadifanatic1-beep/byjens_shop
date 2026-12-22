use async_trait::async_trait;

use crate::{
    features::attribute::{
        application::{
            dtos::AttributeListFilter,
            read_models::{AttributeListItem, AttributeValidationSnapshot},
        },
        domain::AttributeId,
    },
    shared::pagination::PaginatedResult,
};

#[derive(Debug, thiserror::Error)]
pub enum AttributeReadRepositoryError {
    #[error("Failed to execute attribute read query")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),

    #[error("Invalid attribute data stored in database: {0}")]
    InvalidStoredData(String),
}

#[async_trait]
pub trait AttributeReadRepository: Send + Sync {
    async fn list(
        &self,
        filter: AttributeListFilter,
    ) -> Result<PaginatedResult<AttributeListItem>, AttributeReadRepositoryError>;

    /// Loads the snapshot product validation needs for one attribute:
    /// status, data type, and per-option activity.
    async fn find_validation_snapshot(
        &self,
        attribute_id: AttributeId,
    ) -> Result<Option<AttributeValidationSnapshot>, AttributeReadRepositoryError>;
}
