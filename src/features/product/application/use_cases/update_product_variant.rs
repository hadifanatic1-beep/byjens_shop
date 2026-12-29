use std::sync::Arc;

use thiserror::Error;

use crate::features::product::{
    application::{
        ProductVariantDetails, enrich_product_variants_degraded,
        ports::{
            AttributeCatalog, ProductVariantRepository, ProductVariantRepositoryError,
        },
    },
    domain::{ProductError, ProductId, ProductVariantId},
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
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl UpdateProductVariant {
    pub fn new(
        variant_repository: Arc<dyn ProductVariantRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            variant_repository,
            attribute_catalog,
        }
    }

    /// Returns the updated variant with nested attribute/option
    /// details. The update has committed by the time enrichment
    /// runs, so enrichment is best-effort: on catalog failure the
    /// variant is returned with ids intact and nested details as
    /// `None` rather than failing a committed write.
    pub async fn execute(
        &self,
        command: UpdateProductVariantCommand,
    ) -> Result<ProductVariantDetails, UpdateProductVariantError> {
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

        let updated = self
            .variant_repository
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
            })?;

        let mut details = enrich_product_variants_degraded(
            self.attribute_catalog.as_ref(),
            vec![updated],
        )
        .await;

        Ok(details
            .pop()
            .expect("one variant in, one enriched variant out"))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use chrono::Utc;

    use super::*;
    use crate::{
        features::product::{
            application::{
                AttributeCatalogError, MockAttributeCatalog, MockProductVariantRepository,
            },
            domain::{ProductVariant, VariantAttributeOption},
        },
        shared::kernel::{AttributeId, AttributeOptionId},
    };

    fn catalog_for_enrichment() -> MockAttributeCatalog {
        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Ok(HashMap::new()));
        catalog
    }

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

        repository.expect_update().times(1).returning(|variant| {
            assert_eq!(variant.sku(), None);
            Ok(variant)
        });

        let use_case = UpdateProductVariant::new(
            Arc::new(repository),
            Arc::new(catalog_for_enrichment()),
        );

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

        assert_eq!(updated.sku, None);
        assert_eq!(updated.price_minor, 100);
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

        repository.expect_update().times(1).returning(Ok);

        let use_case = UpdateProductVariant::new(
            Arc::new(repository),
            Arc::new(catalog_for_enrichment()),
        );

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

        assert_eq!(updated.sku.as_deref(), Some("OLD-1"));
        assert_eq!(updated.price_minor, 999);
    }

    #[tokio::test]
    async fn should_succeed_with_degraded_details_when_catalog_fails_after_update() {
        let stored = stored_variant();
        let product_id = stored.product_id();
        let variant_id = stored.id();
        let combination = stored.combination().to_vec();

        let mut repository = MockProductVariantRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_, _| Ok(Some(stored.clone())));

        repository.expect_update().times(1).returning(|variant| {
            assert_eq!(variant.price_minor(), 999);
            Ok(variant)
        });

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| {
                Err(AttributeCatalogError::Storage("catalog unavailable".into()))
            });

        let use_case = UpdateProductVariant::new(Arc::new(repository), Arc::new(catalog));

        let updated = use_case
            .execute(UpdateProductVariantCommand {
                product_id,
                variant_id,
                sku: None,
                price_minor: Some(999),
                stock_quantity: None,
            })
            .await
            .expect("committed update must not fail on enrichment");

        assert_eq!(updated.id, variant_id);
        assert_eq!(updated.product_id, product_id);
        assert_eq!(updated.price_minor, 999);
        assert_eq!(updated.options.len(), combination.len());
        assert_eq!(updated.options[0].attribute_id, combination[0].attribute_id);
        assert_eq!(updated.options[0].option_id, combination[0].option_id);
        assert!(
            updated.options[0].attribute.is_none() && updated.options[0].option.is_none(),
            "nested display details are omitted in the degraded response"
        );
    }

    #[tokio::test]
    async fn should_report_not_found_for_missing_variant() {
        let mut repository = MockProductVariantRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_, _| Ok(None));

        // No catalog expectation: a missing variant must fail
        // before any enrichment is attempted.
        let use_case = UpdateProductVariant::new(
            Arc::new(repository),
            Arc::new(MockAttributeCatalog::new()),
        );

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
