use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product::{
        application::{
            dtos::ProductListFilter,
            ports::{ProductRepository, ProductRepositoryError},
        },
        domain::Product,
    },
    shared::pagination::PaginatedResult,
};

pub struct ListProducts {
    repository: Arc<dyn ProductRepository>,
}

impl ListProducts {
    pub fn new(repository: Arc<dyn ProductRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        filter: ProductListFilter,
    ) -> Result<PaginatedResult<Product>, ListProductsError> {
        self.repository
            .list(filter)
            .await
            .map_err(ListProductsError::Unexpected)
    }
}

#[derive(Debug, Error)]
pub enum ListProductsError {
    #[error("Unexpected error while listing products")]
    Unexpected(#[source] ProductRepositoryError),
}
