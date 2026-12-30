use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product::{
        application::{
            ProductDetails, attach_enriched_variants_degraded,
            ports::{
                AttributeCatalog, ProductRepository, ProductRepositoryError, ProductTypeCatalog,
                ProductTypeCatalogError, ProductVariantRepository,
            },
        },
        domain::{ProductError, ProductId},
    },
    shared::kernel::AttributeId,
};

pub struct RemoveProductAttributeValue {
    repository: Arc<dyn ProductRepository>,
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl RemoveProductAttributeValue {
    pub fn new(
        repository: Arc<dyn ProductRepository>,
        variant_repository: Arc<dyn ProductVariantRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            repository,
            variant_repository,
            attribute_catalog,
            product_type_catalog,
        }
    }

    pub async fn execute(
        &self,
        command: RemoveProductAttributeValueCommand,
    ) -> Result<ProductDetails, RemoveProductAttributeValueError> {
        let mut product = self
            .repository
            .find_by_id(command.product_id)
            .await
            .map_err(RemoveProductAttributeValueError::Unexpected)?
            .ok_or(RemoveProductAttributeValueError::ProductNotFound)?;

        let mut variant_axis_ids: Vec<AttributeId> = Vec::new();

        if product
            .attribute_values()
            .iter()
            .any(|value| value.attribute_id() == command.attribute_id)
        {
            let snapshot = self
                .product_type_catalog
                .product_type_snapshot(product.product_type_id())
                .await
                .map_err(RemoveProductAttributeValueError::UnexpectedProductTypeCatalog)?;

            if let Some(snapshot) = &snapshot {
                variant_axis_ids = snapshot
                    .attributes
                    .iter()
                    .filter(|link| link.is_variant_axis)
                    .map(|link| link.attribute_id)
                    .collect();
            }

            let is_required_product_level = snapshot.is_some_and(|snapshot| {
                snapshot.attributes.iter().any(|link| {
                    link.attribute_id == command.attribute_id
                        && link.is_required
                        && !link.is_variant_axis
                })
            });

            if is_required_product_level {
                return Err(RemoveProductAttributeValueError::RequiredAttributeCannotBeRemoved);
            }
        }

        product
            .remove_attribute_value(command.attribute_id)
            .map_err(|error| match error {
                ProductError::AttributeValueNotFound => {
                    RemoveProductAttributeValueError::AttributeValueNotFound
                }
                other => RemoveProductAttributeValueError::Domain(other),
            })?;

        // `has_variants` comes back from the update transaction:
        // it was read on the transaction's connection after the
        // product row lock was taken (the lock variant
        // creation/deletion serialize on), so it is authoritative
        // at this commit's linearization point even if loading
        // variants for the response then fails after commit.
        let (updated, has_variants) = self
            .repository
            .update(product, &variant_axis_ids)
            .await
            .map_err(|error| match error {
                ProductRepositoryError::NotFound => {
                    RemoveProductAttributeValueError::ProductNotFound
                }
                ProductRepositoryError::ProductIsVariable => {
                    RemoveProductAttributeValueError::ProductIsVariable
                }
                ProductRepositoryError::Conflict => {
                    RemoveProductAttributeValueError::ConcurrentModification
                }
                other => RemoveProductAttributeValueError::Unexpected(other),
            })?;

        // The write has committed; enriching the response is
        // best-effort and must not fail a committed write.
        let mut details =
            ProductDetails::from_product_degraded(updated, self.attribute_catalog.as_ref()).await;
        attach_enriched_variants_degraded(
            &mut details,
            self.variant_repository.as_ref(),
            self.attribute_catalog.as_ref(),
            has_variants,
        )
        .await;
        Ok(details)
    }
}

pub struct RemoveProductAttributeValueCommand {
    pub product_id: ProductId,
    pub attribute_id: AttributeId,
}

#[derive(Debug, Error)]
pub enum RemoveProductAttributeValueError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Attribute value not found for this product")]
    AttributeValueNotFound,

    #[error("Product was modified concurrently")]
    ConcurrentModification,

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Required attributes cannot be removed from a product")]
    RequiredAttributeCannotBeRemoved,

    #[error("Product has variants; its axis values are managed by its variants")]
    ProductIsVariable,

    #[error("Unexpected error while removing product attribute value")]
    Unexpected(#[source] ProductRepositoryError),

    #[error("Unexpected error while loading product type")]
    UnexpectedProductTypeCatalog(#[source] ProductTypeCatalogError),
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::features::product::{
        application::{
            MockAttributeCatalog, MockProductRepository, MockProductTypeCatalog,
            MockProductVariantRepository, ProductMode,
            ports::{
                AttributeCatalogError, ProductRepositoryError, ProductTypeAttributeLink,
                ProductTypeSnapshot, ProductTypeStatus, ProductVariantRepositoryError,
            },
        },
        domain::{Product, ProductAttributeValue},
    };
    use crate::shared::kernel::{ProductTypeAxisConfigVersionId, ProductTypeId};

    fn product_with_value(attribute_id: AttributeId) -> Product {
        let mut product = Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            None,
            ProductTypeId::new(),
            ProductTypeAxisConfigVersionId::new(),
            Utc::now(),
        )
        .unwrap();

        product
            .add_attribute_value(
                ProductAttributeValue::with_value(attribute_id, "18 months warranty").unwrap(),
            )
            .unwrap();

        product
    }

    fn product_type_catalog_with_link(
        attribute_id: AttributeId,
        is_required: bool,
    ) -> MockProductTypeCatalog {
        let mut catalog = MockProductTypeCatalog::new();
        catalog
            .expect_product_type_snapshot()
            .times(1)
            .returning(move |_| {
                Ok(Some(ProductTypeSnapshot {
                    status: ProductTypeStatus::Active,
                    attributes: vec![ProductTypeAttributeLink {
                        attribute_id,
                        is_required,
                        is_variant_axis: false,
                    }],
                    current_axis_config_version_id: Some(ProductTypeAxisConfigVersionId::new()),
                }))
            });
        catalog
    }

    /// Variant repository stub for mutation tests: the use case
    /// attaches variants to its response after committing, so
    /// success paths load them once; error paths never load.
    fn variant_repository_without_variants() -> MockProductVariantRepository {
        let mut repository = MockProductVariantRepository::new();
        repository
            .expect_list_by_product()
            .times(0..)
            .returning(|_| Ok(Vec::new()));
        repository
    }

    #[tokio::test]
    async fn should_remove_existing_attribute_value() {
        let attribute_id = AttributeId::new();
        let product = product_with_value(attribute_id);
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(|product, _axis_ids| {
                assert!(product.attribute_values().is_empty());
                Ok((product, false))
            });

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(product_type_catalog_with_link(attribute_id, false)),
        );

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id,
            })
            .await;

        let product = result.expect("Attribute value should be removed");
        assert!(product.attributes.is_empty());
    }

    #[tokio::test]
    async fn should_succeed_with_variable_mode_when_enrichment_fails_after_commit() {
        // The product is Variable (existence reported by the
        // update transaction under the product row lock) and
        // keeps a second attribute value after the
        // removal, so response enrichment really runs. Both the
        // catalog and the variant load fail after commit: the
        // removal must still succeed with degraded nested data,
        // and mode must stay Variable — never falsely Simple.
        let attribute_id = AttributeId::new();
        let other_attribute_id = AttributeId::new();

        let mut product = product_with_value(attribute_id);
        product
            .add_attribute_value(
                ProductAttributeValue::with_value(other_attribute_id, "16").unwrap(),
            )
            .unwrap();
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(move |product, _axis_ids| {
                assert_eq!(product.attribute_values().len(), 1);
                assert_eq!(
                    product.attribute_values()[0].attribute_id(),
                    other_attribute_id
                );
                Ok((product, true))
            });

        let mut attribute_catalog = MockAttributeCatalog::new();
        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Err(AttributeCatalogError::Storage("catalog unavailable".into())));

        let mut variant_repository = MockProductVariantRepository::new();
        variant_repository
            .expect_list_by_product()
            .with(eq(product_id))
            .times(1)
            .returning(|_| {
                Err(ProductVariantRepositoryError::Storage(
                    "variant load failed".into(),
                ))
            });

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository),
            Arc::new(attribute_catalog),
            Arc::new(product_type_catalog_with_link(attribute_id, false)),
        );

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id,
            })
            .await;

        let details = result.expect("committed removal must not fail on enrichment");
        assert_eq!(details.id, product_id);
        assert_eq!(details.mode, ProductMode::Variable);
        assert!(
            details.attributes.is_empty(),
            "remaining value's display details degrade after commit"
        );
        assert!(
            details.variants.is_empty(),
            "embedded variants degrade after commit, mode stays truthful"
        );
    }

    #[tokio::test]
    async fn should_reject_removing_required_attribute_value() {
        let attribute_id = AttributeId::new();
        let product = product_with_value(attribute_id);
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(product_type_catalog_with_link(attribute_id, true)),
        );

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id,
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveProductAttributeValueError::RequiredAttributeCannotBeRemoved)
        ));
    }

    #[tokio::test]
    async fn should_return_product_not_found_when_product_does_not_exist() {
        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(MockProductTypeCatalog::new()),
        );

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id: ProductId::new(),
                attribute_id: AttributeId::new(),
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveProductAttributeValueError::ProductNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_attribute_value_not_found_when_value_is_not_set() {
        let product = product_with_value(AttributeId::new());
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(MockProductTypeCatalog::new()),
        );

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id: AttributeId::new(),
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveProductAttributeValueError::AttributeValueNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_concurrent_modification_when_product_was_modified() {
        let attribute_id = AttributeId::new();
        let product = product_with_value(attribute_id);
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(|_, _axis_ids| Err(ProductRepositoryError::Conflict));

        let use_case = RemoveProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(product_type_catalog_with_link(attribute_id, false)),
        );

        let result = use_case
            .execute(RemoveProductAttributeValueCommand {
                product_id,
                attribute_id,
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveProductAttributeValueError::ConcurrentModification)
        ));
    }
}
