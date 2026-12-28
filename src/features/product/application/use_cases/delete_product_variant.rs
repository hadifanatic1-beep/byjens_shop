use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::ports::{ProductVariantRepository, ProductVariantRepositoryError},
    domain::{ProductId, ProductVariantId},
};

pub struct DeleteProductVariantCommand {
    pub product_id: ProductId,
    pub variant_id: ProductVariantId,
}

#[derive(Debug, Error)]
pub enum DeleteProductVariantError {
    #[error("Product variant not found")]
    VariantNotFound,

    #[error("Variant has stock and cannot be deleted")]
    VariantHasStock,

    #[error("Unexpected error while deleting the product variant")]
    Repository(#[source] ProductVariantRepositoryError),
}

pub struct DeleteProductVariant {
    variant_repository: Arc<dyn ProductVariantRepository>,
}

impl DeleteProductVariant {
    pub fn new(variant_repository: Arc<dyn ProductVariantRepository>) -> Self {
        Self { variant_repository }
    }

    pub async fn execute(
        &self,
        command: DeleteProductVariantCommand,
    ) -> Result<(), DeleteProductVariantError> {
        self.variant_repository
            .find_by_id(command.product_id, command.variant_id)
            .await
            .map_err(DeleteProductVariantError::Repository)?
            .ok_or(DeleteProductVariantError::VariantNotFound)?;

        self.variant_repository
            .delete(command.product_id, command.variant_id)
            .await
            .map_err(|error| match error {
                ProductVariantRepositoryError::NotFound => {
                    DeleteProductVariantError::VariantNotFound
                }
                ProductVariantRepositoryError::VariantHasStock => {
                    DeleteProductVariantError::VariantHasStock
                }
                other => DeleteProductVariantError::Repository(other),
            })
    }
}
