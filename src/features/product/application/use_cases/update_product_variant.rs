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
        Self { variant_repository }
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

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::{
        features::product::{
            application::MockProductVariantRepository, domain::VariantAttributeOption,
        },
        shared::kernel::{AttributeId, AttributeOptionId},
    };

    fn stored_variant() -> ProductVariant {
        ProductVariant::create(
            ProductVariantId::new(),
            ProductId::new(),
            Some("OLD-1".to_owned()),
            100,
            5,
            vec![VariantAttributeOption {
                attribute_id: AttributeId::new(),
                option_id: AttributeOptionId::new(),
            }],
            Utc::now(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn should_clear_sku_when_explicit_null_is_provided() {
        let stored = stored_variant();
        let product_id = stored.product_id();
        let variant_id = stored.id();

        let mut repository = MockProductVariantRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_, _| Ok(Some(stored.clone())));

        repository.expect_update().times(1).returning(|variant, _| {
            assert_eq!(variant.sku(), None);
            Ok(variant)
        });

        let use_case = UpdateProductVariant::new(Arc::new(repository));

        let updated = use_case
            .execute(UpdateProductVariantCommand {
                product_id,
                variant_id,
                sku: Some(None),
                price_minor: None,
                stock_quantity: None,
            })
            .await
            .expect("variant updated");

        assert_eq!(updated.sku(), None);
        assert_eq!(updated.price_minor(), 100);
    }

    #[tokio::test]
    async fn should_keep_sku_and_apply_price_when_sku_absent() {
        let stored = stored_variant();
        let product_id = stored.product_id();
        let variant_id = stored.id();

        let mut repository = MockProductVariantRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_, _| Ok(Some(stored.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(|variant, _| Ok(variant));

        let use_case = UpdateProductVariant::new(Arc::new(repository));

        let updated = use_case
            .execute(UpdateProductVariantCommand {
                product_id,
                variant_id,
                sku: None,
                price_minor: Some(999),
                stock_quantity: None,
            })
            .await
            .expect("variant updated");

        assert_eq!(updated.sku(), Some("OLD-1"));
        assert_eq!(updated.price_minor(), 999);
    }

    #[tokio::test]
    async fn should_report_not_found_for_missing_variant() {
        let mut repository = MockProductVariantRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_, _| Ok(None));

        let use_case = UpdateProductVariant::new(Arc::new(repository));

        let error = use_case
            .execute(UpdateProductVariantCommand {
                product_id: ProductId::new(),
                variant_id: ProductVariantId::new(),
                sku: None,
                price_minor: Some(1),
                stock_quantity: None,
            })
            .await
            .expect_err("missing variant must be reported");

        assert!(matches!(error, UpdateProductVariantError::VariantNotFound));
    }
}
