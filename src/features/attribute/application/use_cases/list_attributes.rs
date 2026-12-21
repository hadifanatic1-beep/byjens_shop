use std::sync::Arc;

use crate::{
    features::attribute::application::{
        dtos::AttributeListFilter,
        ports::{AttributeReadRepository, AttributeReadRepositoryError},
        read_models::AttributeListItem,
    },
    shared::pagination::PaginatedResult,
};

#[derive(Debug, thiserror::Error)]
pub enum ListAttributesError {
    #[error(transparent)]
    Repository(#[from] AttributeReadRepositoryError),
}

pub struct ListAttributes {
    repository: Arc<dyn AttributeReadRepository>,
}

impl ListAttributes {
    pub fn new(repository: Arc<dyn AttributeReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        filter: AttributeListFilter,
    ) -> Result<PaginatedResult<AttributeListItem>, ListAttributesError> {
        Ok(self.repository.list(filter).await?)
    }
}
