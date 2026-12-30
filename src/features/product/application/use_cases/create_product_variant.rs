use std::{collections::HashSet, sync::Arc};

use chrono::Utc;
use thiserror::Error;

use crate::{
    features::product::{
        application::{
            ProductVariantDetails, enrich_product_variants_degraded,
            ports::{
                AttributeCatalog, AttributeCatalogError, AttributeValueCandidate,
                AttributeValueRejection, ProductRepository, ProductRepositoryError,
                ProductTypeCatalog, ProductTypeCatalogError, ProductVariantRepository,
                ProductVariantRepositoryError,
            },
        },
        domain::{
            ProductError, ProductId, ProductVariant, ProductVariantId, VariantAttributeOption,
        },
    },
    shared::kernel::AttributeId,
};

pub struct CreateProductVariantCommand {
    pub product_id: ProductId,
    pub sku: Option<String>,
    pub price_minor: i64,
    pub stock_quantity: i64,
    pub options: Vec<VariantAttributeOption>,
}

#[derive(Debug, Error)]
pub enum CreateProductVariantError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is not active")]
    ProductTypeNotActive,

    #[error("Product type has no variant axes")]
    ProductTypeHasNoVariantAxes,

    #[error("Variant combination contains an attribute that is not a variant axis")]
    AttributeNotAxis,

    #[error("Variant combination does not cover every variant axis")]
    CombinationIncomplete,

    #[error("Variant combination contains the same attribute more than once")]
    DuplicateAttribute,

    #[error("Product still has product-level values for variant axis attributes")]
    ProductHasAxisValues,

    #[error("Product has stock; reduce its stock to zero before creating the first variant")]
    ProductHasStock,

    #[error("Variant axes changed while the variant was being created")]
    VariantAxesChanged,

    #[error("A variant with this combination already exists for the product")]
    CombinationAlreadyExists,

    #[error("A variant with this SKU already exists")]
    SkuAlreadyExists,

    #[error(transparent)]
    InvalidOption(#[from] AttributeValueRejection),

    #[error("Failed to load attribute")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),

    #[error("Unexpected error while loading product type")]
    ProductTypeCatalogUnavailable(#[source] ProductTypeCatalogError),

    #[error("Unexpected error while loading the product")]
    UnexpectedProductLoad(#[source] ProductRepositoryError),

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Unexpected error while creating the product variant")]
    Repository(#[source] ProductVariantRepositoryError),
}

pub struct CreateProductVariant {
    product_repository: Arc<dyn ProductRepository>,
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl CreateProductVariant {
    pub fn new(
        product_repository: Arc<dyn ProductRepository>,
        variant_repository: Arc<dyn ProductVariantRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            product_repository,
            variant_repository,
            attribute_catalog,
            product_type_catalog,
        }
    }

    pub async fn execute(
        &self,
        command: CreateProductVariantCommand,
    ) -> Result<ProductVariantDetails, CreateProductVariantError> {
        let product = self
            .product_repository
            .find_by_id(command.product_id)
            .await
            .map_err(|error| match error {
                ProductRepositoryError::NotFound => CreateProductVariantError::ProductNotFound,
                other => CreateProductVariantError::UnexpectedProductLoad(other),
            })?
            .ok_or(CreateProductVariantError::ProductNotFound)?;

        let snapshot = self
            .product_type_catalog
            .product_type_snapshot(product.product_type_id())
            .await
            .map_err(CreateProductVariantError::ProductTypeCatalogUnavailable)?
            .ok_or(CreateProductVariantError::ProductTypeNotFound)?;

        if !snapshot.status.is_active() {
            return Err(CreateProductVariantError::ProductTypeNotActive);
        }

        let axis_attribute_ids: HashSet<AttributeId> = snapshot
            .attributes
            .iter()
            .filter(|link| link.is_variant_axis)
            .map(|link| link.attribute_id)
            .collect();

        if axis_attribute_ids.is_empty() {
            return Err(CreateProductVariantError::ProductTypeHasNoVariantAxes);
        }

        let combination_attribute_ids: HashSet<AttributeId> = command
            .options
            .iter()
            .map(|option| option.attribute_id)
            .collect();

        if combination_attribute_ids.len() != command.options.len() {
            return Err(CreateProductVariantError::DuplicateAttribute);
        }

        if !combination_attribute_ids
            .iter()
            .all(|attribute_id| axis_attribute_ids.contains(attribute_id))
        {
            return Err(CreateProductVariantError::AttributeNotAxis);
        }

        if combination_attribute_ids != axis_attribute_ids {
            return Err(CreateProductVariantError::CombinationIncomplete);
        }

        // D-A fast path: becoming Variable must not strand
        // product-level axis values. The repository rechecks this
        // authoritatively under the product lock.
        let has_variants = self
            .variant_repository
            .has_variants(command.product_id)
            .await
            .map_err(CreateProductVariantError::Repository)?;

        if !has_variants
            && product
                .attribute_values()
                .iter()
                .any(|value| axis_attribute_ids.contains(&value.attribute_id()))
        {
            return Err(CreateProductVariantError::ProductHasAxisValues);
        }

        let candidates: Vec<(AttributeId, AttributeValueCandidate)> = command
            .options
            .iter()
            .map(|option| {
                (
                    option.attribute_id,
                    AttributeValueCandidate::OptionValue(option.option_id),
                )
            })
            .collect();

        let validated = self
            .attribute_catalog
            .validate_attribute_values(candidates)
            .await
            .map_err(CreateProductVariantError::AttributeCatalogUnavailable)?;

        for result in validated {
            result?;
        }

        let variant = ProductVariant::create(
            ProductVariantId::new(),
            command.product_id,
            command.sku,
            command.price_minor,
            command.stock_quantity,
            command.options,
            Utc::now(),
        )
        .map_err(|error| match error {
            ProductError::DuplicateVariantAttribute => {
                CreateProductVariantError::DuplicateAttribute
            }
            ProductError::EmptyVariantCombination => {
                CreateProductVariantError::CombinationIncomplete
            }
            other => CreateProductVariantError::Domain(other),
        })?;

        self.variant_repository
            .insert(variant.clone())
            .await
            .map_err(|error| match error {
                ProductVariantRepositoryError::NotFound => {
                    CreateProductVariantError::ProductNotFound
                }
                ProductVariantRepositoryError::ProductTypeNotActive => {
                    CreateProductVariantError::ProductTypeNotActive
                }
                ProductVariantRepositoryError::ProductHasAxisValues => {
                    CreateProductVariantError::ProductHasAxisValues
                }
                ProductVariantRepositoryError::ProductHasStock => {
                    CreateProductVariantError::ProductHasStock
                }
                ProductVariantRepositoryError::VariantAxesChanged => {
                    CreateProductVariantError::VariantAxesChanged
                }
                ProductVariantRepositoryError::DuplicateCombination => {
                    CreateProductVariantError::CombinationAlreadyExists
                }
                ProductVariantRepositoryError::DuplicateSku => {
                    CreateProductVariantError::SkuAlreadyExists
                }
                // Transaction-time lifecycle revalidation failures
                // surface with the same codes as catalog validation.
                ProductVariantRepositoryError::AttributeNotFound => {
                    CreateProductVariantError::InvalidOption(
                        AttributeValueRejection::AttributeNotFound,
                    )
                }
                ProductVariantRepositoryError::AttributeNotActive => {
                    CreateProductVariantError::InvalidOption(
                        AttributeValueRejection::AttributeNotActive,
                    )
                }
                ProductVariantRepositoryError::AttributeOptionNotFound => {
                    CreateProductVariantError::InvalidOption(
                        AttributeValueRejection::AttributeOptionNotFound,
                    )
                }
                ProductVariantRepositoryError::AttributeOptionNotActive => {
                    CreateProductVariantError::InvalidOption(
                        AttributeValueRejection::AttributeOptionNotActive,
                    )
                }
                other => CreateProductVariantError::Repository(other),
            })?;

        // The variant has committed; enriching the response is
        // best-effort and must not fail a committed write.
        let mut details =
            enrich_product_variants_degraded(self.attribute_catalog.as_ref(), vec![variant]).await;

        Ok(details
            .pop()
            .expect("one variant in, one enriched variant out"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::product::{application::ports::ProductTypeAttributeLink, domain::Product};
    use crate::{
        features::product::{
            application::{
                MockAttributeCatalog, MockProductRepository, MockProductTypeCatalog,
                MockProductVariantRepository, ProductTypeSnapshot, ProductTypeStatus,
                ValidatedAttributeValue,
            },
            domain::ProductAttributeValue,
        },
        shared::kernel::{
            AttributeId, AttributeOptionId, ProductTypeAxisConfigVersionId, ProductTypeId,
        },
    };

    fn product(product_type_id: ProductTypeId) -> Product {
        Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            None,
            product_type_id,
            ProductTypeAxisConfigVersionId::new(),
            Utc::now(),
        )
        .unwrap()
    }

    fn snapshot(status: ProductTypeStatus, axes: &[AttributeId]) -> ProductTypeSnapshot {
        ProductTypeSnapshot {
            status,
            attributes: axes
                .iter()
                .map(|attribute_id| ProductTypeAttributeLink {
                    attribute_id: *attribute_id,
                    is_required: false,
                    is_variant_axis: true,
                })
                .collect(),
            current_axis_config_version_id: Some(ProductTypeAxisConfigVersionId::new()),
        }
    }

    fn command(
        product_id: ProductId,
        options: Vec<(AttributeId, AttributeOptionId)>,
    ) -> CreateProductVariantCommand {
        CreateProductVariantCommand {
            product_id,
            sku: Some("SKU-1".to_owned()),
            price_minor: 100,
            stock_quantity: 3,
            options: options
                .into_iter()
                .map(|(attribute_id, option_id)| VariantAttributeOption {
                    attribute_id,
                    option_id,
                })
                .collect(),
        }
    }

    struct Fixture {
        product_repository: MockProductRepository,
        variant_repository: MockProductVariantRepository,
        attribute_catalog: MockAttributeCatalog,
        product_type_catalog: MockProductTypeCatalog,
        product: Product,
    }

    fn fixture() -> Fixture {
        let product_type_id = ProductTypeId::new();
        let product = product(product_type_id);

        Fixture {
            product_repository: MockProductRepository::new(),
            variant_repository: MockProductVariantRepository::new(),
            attribute_catalog: MockAttributeCatalog::new(),
            product_type_catalog: MockProductTypeCatalog::new(),
            product,
        }
    }

    impl Fixture {
        fn expect_product(&mut self) {
            let product = self.product.clone();
            self.product_repository
                .expect_find_by_id()
                .times(1)
                .returning(move |_| Ok(Some(product.clone())));
        }

        fn expect_snapshot(&mut self, snapshot: ProductTypeSnapshot) {
            self.product_type_catalog
                .expect_product_type_snapshot()
                .times(1)
                .returning(move |_| Ok(Some(snapshot.clone())));
        }

        fn use_case(self) -> CreateProductVariant {
            CreateProductVariant::new(
                Arc::new(self.product_repository),
                Arc::new(self.variant_repository),
                Arc::new(self.attribute_catalog),
                Arc::new(self.product_type_catalog),
            )
        }
    }

    #[tokio::test]
    async fn should_create_variant_when_combination_matches_axes() {
        let mut fixture = fixture();
        let axis = AttributeId::new();
        let option = AttributeOptionId::new();
        let product_id = fixture.product.id();

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Active, &[axis]));

        fixture
            .variant_repository
            .expect_has_variants()
            .times(1)
            .returning(|_| Ok(false));

        fixture
            .attribute_catalog
            .expect_validate_attribute_values()
            .times(1)
            .returning(move |_| Ok(vec![Ok(ValidatedAttributeValue::OptionValue(option))]));

        fixture
            .variant_repository
            .expect_insert()
            .times(1)
            .returning(|_| Ok(()));

        fixture
            .attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Ok(Default::default()));

        let variant = fixture
            .use_case()
            .execute(command(product_id, vec![(axis, option)]))
            .await
            .expect("variant created");

        assert_eq!(variant.product_id, product_id);
        assert_eq!(variant.sku.as_deref(), Some("SKU-1"));
        assert_eq!(variant.options.len(), 1);
        assert_eq!(variant.options[0].attribute_id, axis);
        assert_eq!(variant.options[0].option_id, option);
    }

    #[tokio::test]
    async fn should_succeed_with_degraded_details_when_catalog_fails_after_insert() {
        let mut fixture = fixture();
        let axis = AttributeId::new();
        let option = AttributeOptionId::new();
        let product_id = fixture.product.id();

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Active, &[axis]));

        fixture
            .variant_repository
            .expect_has_variants()
            .times(1)
            .returning(|_| Ok(false));

        fixture
            .attribute_catalog
            .expect_validate_attribute_values()
            .times(1)
            .returning(move |_| Ok(vec![Ok(ValidatedAttributeValue::OptionValue(option))]));

        fixture
            .variant_repository
            .expect_insert()
            .times(1)
            .returning(|_| Ok(()));

        // The insert commits, then the catalog fails while
        // enriching the response: creation must still succeed.
        fixture
            .attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Err(AttributeCatalogError::Storage("catalog unavailable".into())));

        let variant = fixture
            .use_case()
            .execute(command(product_id, vec![(axis, option)]))
            .await
            .expect("committed insert must not fail on enrichment");

        assert_eq!(variant.product_id, product_id);
        assert_eq!(variant.sku.as_deref(), Some("SKU-1"));
        assert_eq!(variant.options.len(), 1);
        assert_eq!(variant.options[0].attribute_id, axis);
        assert_eq!(variant.options[0].option_id, option);
        assert!(
            variant.options[0].attribute.is_none() && variant.options[0].option.is_none(),
            "nested display details are omitted in the degraded response"
        );
    }

    #[tokio::test]
    async fn should_reject_attribute_that_is_not_an_axis() {
        let mut fixture = fixture();
        let axis = AttributeId::new();
        let other = AttributeId::new();
        let product_id = fixture.product.id();

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Active, &[axis]));

        let error = fixture
            .use_case()
            .execute(command(product_id, vec![(other, AttributeOptionId::new())]))
            .await
            .expect_err("non-axis attribute must be rejected");

        assert!(matches!(error, CreateProductVariantError::AttributeNotAxis));
    }

    #[tokio::test]
    async fn should_reject_incomplete_combination() {
        let mut fixture = fixture();
        let axis_a = AttributeId::new();
        let axis_b = AttributeId::new();
        let product_id = fixture.product.id();

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Active, &[axis_a, axis_b]));

        let error = fixture
            .use_case()
            .execute(command(
                product_id,
                vec![(axis_a, AttributeOptionId::new())],
            ))
            .await
            .expect_err("incomplete combination must be rejected");

        assert!(matches!(
            error,
            CreateProductVariantError::CombinationIncomplete
        ));
    }

    #[tokio::test]
    async fn should_reject_duplicate_attribute_in_combination() {
        let mut fixture = fixture();
        let axis = AttributeId::new();
        let product_id = fixture.product.id();

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Active, &[axis]));

        let error = fixture
            .use_case()
            .execute(command(
                product_id,
                vec![
                    (axis, AttributeOptionId::new()),
                    (axis, AttributeOptionId::new()),
                ],
            ))
            .await
            .expect_err("duplicate attribute must be rejected");

        assert!(matches!(
            error,
            CreateProductVariantError::DuplicateAttribute
        ));
    }

    #[tokio::test]
    async fn should_reject_first_variant_when_product_has_axis_values() {
        let mut fixture = fixture();
        let axis = AttributeId::new();
        let product_id = fixture.product.id();

        fixture.product = {
            let mut product = fixture.product.clone();
            product
                .add_attribute_value(ProductAttributeValue::with_option(
                    axis,
                    AttributeOptionId::new(),
                ))
                .expect("valid axis value");
            product
        };

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Active, &[axis]));

        fixture
            .variant_repository
            .expect_has_variants()
            .times(1)
            .returning(|_| Ok(false));

        let error = fixture
            .use_case()
            .execute(command(product_id, vec![(axis, AttributeOptionId::new())]))
            .await
            .expect_err("D-A must reject the first variant");

        assert!(matches!(
            error,
            CreateProductVariantError::ProductHasAxisValues
        ));
    }

    #[tokio::test]
    async fn should_reject_create_for_non_active_product_type() {
        let mut fixture = fixture();
        let axis = AttributeId::new();
        let product_id = fixture.product.id();

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Draft, &[axis]));

        let error = fixture
            .use_case()
            .execute(command(product_id, vec![(axis, AttributeOptionId::new())]))
            .await
            .expect_err("draft type must reject variant creation");

        assert!(matches!(
            error,
            CreateProductVariantError::ProductTypeNotActive
        ));
    }

    #[tokio::test]
    async fn should_reject_create_when_type_has_no_axes() {
        let mut fixture = fixture();
        let product_id = fixture.product.id();

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Active, &[]));

        let error = fixture
            .use_case()
            .execute(command(product_id, vec![]))
            .await
            .expect_err("type without axes must reject variant creation");

        assert!(matches!(
            error,
            CreateProductVariantError::ProductTypeHasNoVariantAxes
        ));
    }

    #[tokio::test]
    async fn should_map_repository_duplicate_combination() {
        let mut fixture = fixture();
        let axis = AttributeId::new();
        let option = AttributeOptionId::new();
        let product_id = fixture.product.id();

        fixture.expect_product();
        fixture.expect_snapshot(snapshot(ProductTypeStatus::Active, &[axis]));

        fixture
            .variant_repository
            .expect_has_variants()
            .times(1)
            .returning(|_| Ok(true));

        fixture
            .attribute_catalog
            .expect_validate_attribute_values()
            .times(1)
            .returning(move |_| Ok(vec![Ok(ValidatedAttributeValue::OptionValue(option))]));

        fixture
            .variant_repository
            .expect_insert()
            .times(1)
            .returning(|_| Err(ProductVariantRepositoryError::DuplicateCombination));

        let error = fixture
            .use_case()
            .execute(command(product_id, vec![(axis, option)]))
            .await
            .expect_err("duplicate combination must surface");

        assert!(matches!(
            error,
            CreateProductVariantError::CombinationAlreadyExists
        ));
    }
}
