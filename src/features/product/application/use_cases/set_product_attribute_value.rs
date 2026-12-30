use std::collections::HashSet;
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
            use_cases::attribute_value_validation::{
                ProductAttributeValueValidationError, build_product_attribute_value,
            },
        },
        domain::ProductId,
    },
    shared::kernel::{AttributeId, AttributeOptionId},
};

pub struct SetProductAttributeValue {
    repository: Arc<dyn ProductRepository>,
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl SetProductAttributeValue {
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
        command: SetProductAttributeValueCommand,
    ) -> Result<ProductDetails, SetProductAttributeValueError> {
        let mut product = self
            .repository
            .find_by_id(command.product_id)
            .await
            .map_err(SetProductAttributeValueError::Unexpected)?
            .ok_or(SetProductAttributeValueError::ProductNotFound)?;

        let snapshot = self
            .product_type_catalog
            .product_type_snapshot(product.product_type_id())
            .await
            .map_err(SetProductAttributeValueError::UnexpectedProductTypeCatalog)?
            .ok_or(SetProductAttributeValueError::ProductTypeNotFound)?;

        if !snapshot.status.is_active() {
            return Err(SetProductAttributeValueError::ProductTypeNotActive);
        }

        let variant_axis_ids: Vec<AttributeId> = snapshot
            .attributes
            .iter()
            .filter(|link| link.is_variant_axis)
            .map(|link| link.attribute_id)
            .collect();

        let allowed_attribute_ids: HashSet<AttributeId> = snapshot
            .attributes
            .into_iter()
            .map(|link| link.attribute_id)
            .collect();

        let value = build_product_attribute_value(
            self.attribute_catalog.as_ref(),
            command.attribute_id,
            command.option_id,
            command.value,
            &allowed_attribute_ids,
        )
        .await?;

        product.set_attribute_value(value);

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
                ProductRepositoryError::NotFound => SetProductAttributeValueError::ProductNotFound,
                ProductRepositoryError::ProductIsVariable => {
                    SetProductAttributeValueError::ProductIsVariable
                }
                ProductRepositoryError::Conflict => {
                    SetProductAttributeValueError::ConcurrentModification
                }
                // Transaction-time revalidation failures surface
                // with the same codes as catalog validation.
                ProductRepositoryError::AttributeNotAllowedForProductType => {
                    SetProductAttributeValueError::AttributeValue(
                        ProductAttributeValueValidationError::AttributeNotAllowedForProductType,
                    )
                }
                ProductRepositoryError::AttributeNotFound => {
                    SetProductAttributeValueError::AttributeValue(
                        ProductAttributeValueValidationError::AttributeNotFound,
                    )
                }
                ProductRepositoryError::AttributeNotActive => {
                    SetProductAttributeValueError::AttributeValue(
                        ProductAttributeValueValidationError::AttributeNotActive,
                    )
                }
                ProductRepositoryError::AttributeOptionNotFound => {
                    SetProductAttributeValueError::AttributeValue(
                        ProductAttributeValueValidationError::AttributeOptionNotFound,
                    )
                }
                ProductRepositoryError::AttributeOptionNotActive => {
                    SetProductAttributeValueError::AttributeValue(
                        ProductAttributeValueValidationError::AttributeOptionNotActive,
                    )
                }
                other => SetProductAttributeValueError::Unexpected(other),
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

pub struct SetProductAttributeValueCommand {
    pub product_id: ProductId,
    pub attribute_id: AttributeId,
    pub option_id: Option<AttributeOptionId>,
    pub value: Option<String>,
}

#[derive(Debug, Error)]
pub enum SetProductAttributeValueError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Product was modified concurrently")]
    ConcurrentModification,

    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is not active")]
    ProductTypeNotActive,

    #[error("Product has variants; its axis values are managed by its variants")]
    ProductIsVariable,

    #[error("Unexpected error while loading product type")]
    UnexpectedProductTypeCatalog(#[source] ProductTypeCatalogError),

    #[error(transparent)]
    AttributeValue(#[from] ProductAttributeValueValidationError),

    #[error("Unexpected error while setting product attribute value")]
    Unexpected(#[source] ProductRepositoryError),
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use chrono::Utc;
    use mockall::predicate::{always, eq};

    use super::*;
    use crate::features::product::{
        application::{
            MockAttributeCatalog, MockProductRepository, MockProductTypeCatalog,
            MockProductVariantRepository, ProductAttributeValueDetails, ProductMode,
            ports::{
                AttributeCatalogDetails, AttributeCatalogError, AttributeCatalogOptionDetails,
                AttributeValueRejection, ProductRepositoryError, ProductTypeAttributeLink,
                ProductTypeSnapshot, ProductTypeStatus, ProductVariantRepositoryError,
                ValidatedAttributeValue,
            },
        },
        domain::{Product, ProductAttributeValue},
    };
    use crate::{
        features::product::application::use_cases::attribute_value_validation::ProductAttributeValueValidationError,
        shared::kernel::{ProductTypeAxisConfigVersionId, ProductTypeId},
    };

    fn product() -> Product {
        Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            None,
            ProductTypeId::new(),
            ProductTypeAxisConfigVersionId::new(),
            Utc::now(),
        )
        .unwrap()
    }

    fn active_product_type_catalog(attribute_ids: Vec<AttributeId>) -> MockProductTypeCatalog {
        let mut catalog = MockProductTypeCatalog::new();
        catalog
            .expect_product_type_snapshot()
            .times(1)
            .returning(move |_| {
                Ok(Some(ProductTypeSnapshot {
                    status: ProductTypeStatus::Active,
                    attributes: attribute_ids
                        .iter()
                        .map(|&attribute_id| ProductTypeAttributeLink {
                            attribute_id,
                            is_required: false,
                            is_variant_axis: false,
                        })
                        .collect(),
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
    async fn should_set_option_value_on_product() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .with(eq(attribute_id), always())
            .times(1)
            .returning(move |_, _| Ok(ValidatedAttributeValue::OptionValue(option_id)));

        let attribute_details = HashMap::from([(
            attribute_id,
            AttributeCatalogDetails {
                code: "color".to_owned(),
                title_fa: "رنگ".to_owned(),
                title_en: "Color".to_owned(),
                data_type: "select".to_owned(),
                unit: None,
                options: vec![AttributeCatalogOptionDetails {
                    id: option_id,
                    code: "red".to_owned(),
                    title_fa: "قرمز".to_owned(),
                    title_en: "Red".to_owned(),
                }],
            },
        )]);

        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(move |_| Ok(attribute_details.clone()));

        repository
            .expect_update()
            .times(1)
            .returning(move |product, _axis_ids| {
                assert_eq!(product.attribute_values().len(), 1);
                assert_eq!(product.attribute_values()[0].option_id(), Some(option_id));
                Ok((product, false))
            });

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(option_id),
                value: None,
            })
            .await;

        let product = result.expect("Attribute value should be set");
        assert_eq!(product.attributes.len(), 1);
        assert_eq!(product.attributes[0].code, "color");
        assert_eq!(product.attributes[0].values.len(), 1);

        let ProductAttributeValueDetails::Option(option) = &product.attributes[0].values[0] else {
            panic!("expected the resolved value to be the selected option");
        };
        assert_eq!(option.code, "red");
    }

    #[tokio::test]
    async fn should_succeed_with_degraded_details_when_catalog_enrichment_fails_after_commit() {
        let product = product();
        let product_id = product.id();
        let committed_title_fa = product.title_fa().clone();

        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .with(eq(attribute_id), always())
            .times(1)
            .returning(move |_, _| Ok(ValidatedAttributeValue::OptionValue(option_id)));

        // The write commits (update below), then the catalog
        // fails while enriching the response. The mutation must
        // still succeed — a 500 here would misreport a committed
        // write as failed and invite a duplicate retry.
        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Err(AttributeCatalogError::Storage("catalog unavailable".into())));

        repository
            .expect_update()
            .times(1)
            .returning(move |product, _axis_ids| {
                assert_eq!(product.attribute_values().len(), 1);
                Ok((product, false))
            });

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(option_id),
                value: None,
            })
            .await;

        let details = result.expect("committed write must not fail on enrichment");
        assert_eq!(details.id, product_id);
        assert_eq!(details.title_fa, committed_title_fa);
        assert_eq!(details.mode, ProductMode::Simple);
        assert!(
            details.attributes.is_empty(),
            "nested display details are omitted in the degraded response"
        );
    }

    #[tokio::test]
    async fn should_report_variable_mode_when_variant_load_fails_after_commit() {
        // The product is Variable (existence reported by the
        // update transaction under the product row lock).
        // Catalog enrichment AND the variant load both
        // fail after commit: the write must still succeed with
        // degraded nested data, and mode must stay Variable —
        // never falsely Simple from the empty embedded list.
        let product = product();
        let product_id = product.id();
        let committed_title_fa = product.title_fa().clone();

        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .with(eq(attribute_id), always())
            .times(1)
            .returning(move |_, _| Ok(ValidatedAttributeValue::OptionValue(option_id)));

        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Err(AttributeCatalogError::Storage("catalog unavailable".into())));

        repository
            .expect_update()
            .times(1)
            .returning(move |product, _axis_ids| {
                assert_eq!(product.attribute_values().len(), 1);
                assert_eq!(product.attribute_values()[0].option_id(), Some(option_id));
                Ok((product, true))
            });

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

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(option_id),
                value: None,
            })
            .await;

        let details = result.expect("committed write must not fail on enrichment");
        assert_eq!(details.id, product_id);
        assert_eq!(details.title_fa, committed_title_fa);
        assert_eq!(details.mode, ProductMode::Variable);
        assert!(details.attributes.is_empty());
        assert!(details.variants.is_empty());
    }

    #[tokio::test]
    async fn should_replace_existing_attribute_value() {
        let attribute_id = AttributeId::new();
        let existing = ProductAttributeValue::with_value(attribute_id, "old value").unwrap();

        let mut product = product();
        product.add_attribute_value(existing).unwrap();
        let product_id = product.id();

        let option_id = AttributeOptionId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .times(1)
            .returning(move |_, _| Ok(ValidatedAttributeValue::OptionValue(option_id)));

        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Ok(HashMap::new()));

        repository
            .expect_update()
            .times(1)
            .returning(move |product, _axis_ids| {
                assert_eq!(product.attribute_values().len(), 1);
                assert_eq!(product.attribute_values()[0].option_id(), Some(option_id));
                Ok((product, false))
            });

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(option_id),
                value: None,
            })
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_product_not_found_when_product_does_not_exist() {
        let mut repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(MockProductTypeCatalog::new()),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id: ProductId::new(),
                attribute_id: AttributeId::new(),
                option_id: Some(AttributeOptionId::new()),
                value: None,
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::ProductNotFound)
        ));
    }

    #[tokio::test]
    async fn should_reject_attribute_not_linked_to_product_type() {
        let product = product();
        let product_id = product.id();

        let linked_attribute_id = AttributeId::new();
        let unlinked_attribute_id = AttributeId::new();

        let mut repository = MockProductRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(product_id))
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        // The attribute catalog mock deliberately has no expectations:
        // applicability is decided by the product type links alone, so
        // the catalog must not be consulted for an unlinked attribute,
        // and the repository update must not happen either.
        let attribute_catalog = MockAttributeCatalog::new();

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![linked_attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id: unlinked_attribute_id,
                option_id: None,
                value: Some("18 months warranty".to_owned()),
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::AttributeValue(
                ProductAttributeValueValidationError::AttributeNotAllowedForProductType
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_option_required_for_free_value_on_select_attribute() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .times(1)
            .returning(|_, _| {
                Err(AttributeCatalogError::Rejected(
                    AttributeValueRejection::OptionRequired,
                ))
            });

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: None,
                value: Some("red".to_owned()),
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::AttributeValue(
                ProductAttributeValueValidationError::OptionRequired
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_option_not_active_for_inactive_option() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let inactive_option_id = AttributeOptionId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .times(1)
            .returning(|_, _| {
                Err(AttributeCatalogError::Rejected(
                    AttributeValueRejection::AttributeOptionNotActive,
                ))
            });

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(inactive_option_id),
                value: None,
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::AttributeValue(
                ProductAttributeValueValidationError::AttributeOptionNotActive
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_concurrent_modification_when_product_was_modified() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .times(1)
            .returning(move |_, _| Ok(ValidatedAttributeValue::OptionValue(option_id)));

        repository
            .expect_update()
            .times(1)
            .returning(|_, _axis_ids| Err(ProductRepositoryError::Conflict));

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: Some(option_id),
                value: None,
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::ConcurrentModification)
        ));
    }

    #[tokio::test]
    async fn should_normalize_boolean_attribute_value() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .times(1)
            .returning(|_, _| Ok(ValidatedAttributeValue::FreeValue("true".to_owned())));

        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Ok(HashMap::new()));

        repository
            .expect_update()
            .times(1)
            .returning(|product, _axis_ids| {
                assert_eq!(product.attribute_values()[0].value(), Some("true"));
                Ok((product, false))
            });

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: None,
                value: Some(" TRUE ".to_owned()),
            })
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_invalid_value_for_non_numeric_number_attribute() {
        let product = product();
        let product_id = product.id();

        let attribute_id = AttributeId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        attribute_catalog
            .expect_validate_attribute_value()
            .times(1)
            .returning(|_, _| {
                Err(AttributeCatalogError::Rejected(
                    AttributeValueRejection::InvalidValue,
                ))
            });

        let use_case = SetProductAttributeValue::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(SetProductAttributeValueCommand {
                product_id,
                attribute_id,
                option_id: None,
                value: Some("not-a-number".to_owned()),
            })
            .await;

        assert!(matches!(
            result,
            Err(SetProductAttributeValueError::AttributeValue(
                ProductAttributeValueValidationError::InvalidValue
            ))
        ));
    }
}
