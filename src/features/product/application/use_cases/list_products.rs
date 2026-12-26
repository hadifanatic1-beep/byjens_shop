use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product::application::{
        ProductDetails, ProductListFilter,
        ports::{
            AttributeCatalog, AttributeCatalogError, ProductRepository, ProductRepositoryError,
        },
    },
    shared::pagination::PaginatedResult,
};

pub struct ListProducts {
    repository: Arc<dyn ProductRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl ListProducts {
    pub fn new(
        repository: Arc<dyn ProductRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            repository,
            attribute_catalog,
        }
    }

    pub async fn execute(
        &self,
        filter: ProductListFilter,
    ) -> Result<PaginatedResult<ProductDetails>, ListProductsError> {
        let result = self
            .repository
            .list(filter)
            .await
            .map_err(ListProductsError::Unexpected)?;

        let items = ProductDetails::from_products(result.items, self.attribute_catalog.as_ref())
            .await
            .map_err(ListProductsError::AttributeDetailsUnavailable)?;

        Ok(PaginatedResult {
            items,
            total: result.total,
            page: result.page,
            per_page: result.per_page,
        })
    }
}

#[derive(Debug, Error)]
pub enum ListProductsError {
    #[error("Unexpected error while listing products")]
    Unexpected(#[source] ProductRepositoryError),

    #[error("Failed to load attribute details")]
    AttributeDetailsUnavailable(#[source] AttributeCatalogError),
}
