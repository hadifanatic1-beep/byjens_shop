use chrono::{DateTime, Utc};
use mockall::automock;

use crate::features::attribute::domain::{
    Attribute, AttributeCode, AttributeError, AttributeId, AttributeOption, AttributeOptionId,
};

#[derive(Debug, thiserror::Error)]
pub enum AttributeRepositoryError {
    #[error("Attribute code already exists")]
    DuplicateCode,

    #[error("Attribute was not found")]
    NotFound,

    #[error("Attribute was modified concurrently")]
    Conflict,

    #[error("Duplicate attribute option code")]
    DuplicateOptionCode,

    #[error("Duplicate attribute option sort order")]
    DuplicateOptionSortOrder,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error("Invalid attribute data stored in database: {0}")]
    InvalidStoredData(String),

    #[error("Attribute storage operation failed")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[automock]
#[async_trait::async_trait]
pub trait AttributeRepository: Send + Sync {
    async fn insert(&self, attribute: Attribute) -> Result<(), AttributeRepositoryError>;

    async fn find_by_id(
        &self,
        id: AttributeId,
    ) -> Result<Option<Attribute>, AttributeRepositoryError>;

    async fn find_by_code(
        &self,
        code: &AttributeCode,
    ) -> Result<Option<Attribute>, AttributeRepositoryError>;

    async fn reorder_options(
        &self,
        attribute_id: AttributeId,
        option_id: AttributeOptionId,
        new_position: i32,
        now: DateTime<Utc>,
    ) -> Result<(), AttributeRepositoryError>;

    async fn update(
        &self,
        attribute: Attribute,
        expected_updated_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<Attribute, AttributeRepositoryError>;
}
