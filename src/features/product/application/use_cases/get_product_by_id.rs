use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::{
        ProductDetails,
        ports::{
            AttributeCatalog, AttributeCatalogError, ProductRepository, ProductRepositoryError,
        },
    },
    domain::ProductId,
};

pub struct GetProductById {
    repository: Arc<dyn ProductRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl GetProductById {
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
        id: ProductId,
    ) -> Result<Option<ProductDetails>, GetProductByIdError> {
        let product = self
            .repository
            .find_by_id(id)
            .await
            .map_err(GetProductByIdError::Unexpected)?;

        match product {
            Some(product) => {
                let details =
                    ProductDetails::from_product(product, self.attribute_catalog.as_ref())
                        .await
                        .map_err(GetProductByIdError::AttributeDetailsUnavailable)?;
                Ok(Some(details))
            }
            None => Ok(None),
        }
    }
}

#[derive(Debug, Error)]
pub enum GetProductByIdError {
    #[error("Unexpected error while retrieving product")]
    Unexpected(#[source] ProductRepositoryError),

    #[error("Failed to load attribute details")]
    AttributeDetailsUnavailable(#[source] AttributeCatalogError),
}
