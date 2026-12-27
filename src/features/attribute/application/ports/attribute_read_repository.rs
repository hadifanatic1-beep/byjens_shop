use std::collections::HashMap;

use async_trait::async_trait;

use crate::{
    features::attribute::{
        application::{
            dtos::AttributeListFilter,
            read_models::{AttributeDetails, AttributeListItem, AttributeValidationSnapshot},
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

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait AttributeReadRepository: Send + Sync {
    async fn list(
        &self,
        filter: AttributeListFilter,
    ) -> Result<PaginatedResult<AttributeListItem>, AttributeReadRepositoryError>;

    /// Loads the snapshot product validation needs for one attribute:
    /// status, data type, and per-option activity. This is an allocation-time
    /// acceptance check; already-stored product values are grandfathered.
    async fn find_validation_snapshots(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeValidationSnapshot>, AttributeReadRepositoryError>;

    /// Loads display details (code, titles, data type, unit, options)
    /// for the given attributes. Attributes that do not exist are
    /// omitted from the result.
    async fn find_details_by_ids(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeDetails>, AttributeReadRepositoryError>;

    /// Storefront contract: loads display details for **active**
    /// attributes only, with **active options only**. Deliberately
    /// separate from `find_details_by_ids`, which serves historical
    /// and admin display and returns attributes of any status with
    /// all options.
    async fn find_active_details_by_ids(
        &self,
        attribute_ids: &[AttributeId],
    ) -> Result<HashMap<AttributeId, AttributeDetails>, AttributeReadRepositoryError>;
}
