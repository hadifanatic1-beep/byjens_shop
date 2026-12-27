use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::ports::{ProductVariantRepository, ProductVariantRepositoryError},
    domain::{ProductError, ProductId, ProductVariant, ProductVariantId},
};

/// PATCH semantics for variant fields: `None` leaves the field
/// unchanged; for `sku`, `Some(None)` clears it and `Some(Some(sku))`
/// sets it (normalized by the domain: trimmed, empty becomes `None`).
pub struct UpdateProductVariantCommand {
    pub product_id: ProductId,
    pub variant_id: ProductVariantId,
    pub sku: Option<Option<String>>,
    pub price_minor: Option<i64>,
    pub stock_quantity: Option<i64>,
}

#[derive(Debug, Error)]
pub enum UpdateProductVariantError {
    #[error("Product variant not found")]
    VariantNotFound,

    #[error("Product variant was modified concurrently")]
    ConcurrentModification,

    #[error("A variant with this SKU already exists")]
    SkuAlreadyExists,

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Unexpected error while updating the product variant")]
    Repository(#[source] ProductVariantRepositoryError),
}

pub struct UpdateProductVariant {
    variant_repository: Arc<dyn ProductVariantRepository>,
}

impl UpdateProductVariant {
    pub fn new(variant_repository: Arc<dyn ProductVariantRepository>) -> Self {
        Self {
            variant_repository,
        }
    }

    pub async fn execute(
        &self,
        command: UpdateProductVariantCommand,
    ) -> Result<ProductVariant, UpdateProductVariantError> {
        let mut variant = self
            .variant_repository
            .find_by_id(command.product_id, command.variant_id)
            .await
            .map_err(UpdateProductVariantError::Repository)?
            .ok_or(UpdateProductVariantError::VariantNotFound)?;

        if let Some(sku) = command.sku {
            variant.change_sku(sku)?;
        }

        if let Some(price_minor) = command.price_minor {
            variant.change_price(price_minor)?;
        }

        if let Some(stock_quantity) = command.stock_quantity {
            variant.change_stock_quantity(stock_quantity)?;
        }

        self.variant_repository
            .update(variant)
            .await
            .map_err(|error| match error {
                ProductVariantRepositoryError::NotFound => {
                    UpdateProductVariantError::VariantNotFound
                }
                ProductVariantRepositoryError::Conflict => {
                    UpdateProductVariantError::ConcurrentModification
                }
                ProductVariantRepositoryError::DuplicateSku => {
                    UpdateProductVariantError::SkuAlreadyExists
                }
                other => UpdateProductVariantError::Repository(other),
            })
    }
}
