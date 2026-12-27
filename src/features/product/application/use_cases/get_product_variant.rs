use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::ports::{ProductVariantRepository, ProductVariantRepositoryError},
    domain::{ProductId, ProductVariant, ProductVariantId},
};

#[derive(Debug, Error)]
pub enum GetProductVariantError {
    #[error("Product variant not found")]
    VariantNotFound,

    #[error("Unexpected error while loading the product variant")]
    Repository(#[source] ProductVariantRepositoryError),
}

pub struct GetProductVariant {
    variant_repository: Arc<dyn ProductVariantRepository>,
}

impl GetProductVariant {
    pub fn new(variant_repository: Arc<dyn ProductVariantRepository>) -> Self {
        Self {
            variant_repository,
        }
    }

    pub async fn execute(
        &self,
        product_id: ProductId,
        variant_id: ProductVariantId,
    ) -> Result<ProductVariant, GetProductVariantError> {
        self.variant_repository
            .find_by_id(product_id, variant_id)
            .await
            .map_err(GetProductVariantError::Repository)?
            .ok_or(GetProductVariantError::VariantNotFound)
    }
}
