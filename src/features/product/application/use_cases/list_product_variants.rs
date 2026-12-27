use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::ports::{ProductVariantRepository, ProductVariantRepositoryError},
    domain::{ProductId, ProductVariant},
};

#[derive(Debug, Error)]
pub enum ListProductVariantsError {
    #[error("Unexpected error while loading product variants")]
    Repository(#[source] ProductVariantRepositoryError),
}

pub struct ListProductVariants {
    variant_repository: Arc<dyn ProductVariantRepository>,
}

impl ListProductVariants {
    pub fn new(variant_repository: Arc<dyn ProductVariantRepository>) -> Self {
        Self {
            variant_repository,
        }
    }

    pub async fn execute(
        &self,
        product_id: ProductId,
    ) -> Result<Vec<ProductVariant>, ListProductVariantsError> {
        self.variant_repository
            .list_by_product(product_id)
            .await
            .map_err(ListProductVariantsError::Repository)
    }

    /// Batch read used when embedding variants into product
    /// responses: one query for many products instead of one per
    /// product.
    pub async fn execute_for_products(
        &self,
        product_ids: &[ProductId],
    ) -> Result<Vec<ProductVariant>, ListProductVariantsError> {
        self.variant_repository
            .list_by_products(product_ids)
            .await
            .map_err(ListProductVariantsError::Repository)
    }
}
