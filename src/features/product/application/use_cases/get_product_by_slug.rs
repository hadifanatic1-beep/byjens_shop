use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::{
        ProductDetails,
        ports::{
            AttributeCatalog, AttributeCatalogError, ProductRepository, ProductRepositoryError,
        },
    },
    domain::ProductSlug,
};

pub struct GetProductBySlug {
    repository: Arc<dyn ProductRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl GetProductBySlug {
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
        slug: ProductSlug,
    ) -> Result<Option<ProductDetails>, GetProductBySlugError> {
        let product = self
            .repository
            .find_by_slug(&slug)
            .await
            .map_err(GetProductBySlugError::Unexpected)?;

        match product {
            Some(product) => {
                let details =
                    ProductDetails::from_product(product, self.attribute_catalog.as_ref())
                        .await
                        .map_err(GetProductBySlugError::AttributeDetailsUnavailable)?;
                Ok(Some(details))
            }
            None => Ok(None),
        }
    }
}

#[derive(Debug, Error)]
pub enum GetProductBySlugError {
    #[error("Unexpected error while retrieving product")]
    Unexpected(#[source] ProductRepositoryError),

    #[error("Failed to load attribute details")]
    AttributeDetailsUnavailable(#[source] AttributeCatalogError),
}
