use std::sync::Arc;

use crate::{
    features::product_type::application::{
        dtos::ProductTypeListFilter,
        ports::{ProductTypeReadRepository, ProductTypeReadRepositoryError},
        read_models::ProductTypeListItem,
    },
    shared::pagination::PaginatedResult,
};

#[derive(Debug, thiserror::Error)]
pub enum ListProductTypesError {
    #[error(transparent)]
    Repository(#[from] ProductTypeReadRepositoryError),
}

pub struct ListProductTypes {
    repository: Arc<dyn ProductTypeReadRepository>,
}

impl ListProductTypes {
    pub fn new(repository: Arc<dyn ProductTypeReadRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        filter: ProductTypeListFilter,
    ) -> Result<PaginatedResult<ProductTypeListItem>, ListProductTypesError> {
        Ok(self.repository.list(filter).await?)
    }
}
