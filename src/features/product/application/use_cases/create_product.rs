use std::collections::HashSet;
use std::sync::Arc;

use chrono::Utc;
use thiserror::Error;

use crate::features::product::{
    application::{
        dtos::{ProductAttributeValueInput, ProductDetails, ProductImageInput},
        ports::{
            AttributeCatalog, ProductRepository, ProductRepositoryError, ProductTypeCatalog,
            ProductTypeCatalogError,
        },
        use_cases::attribute_value_validation::{
            ProductAttributeValueValidationError, build_product_attribute_values,
        },
    },
    domain::{Product, ProductError, ProductId, ProductImage},
};
use crate::shared::kernel::{AttributeId, CategoryId, ProductTypeId};

pub struct CreateProduct {
    repository: Arc<dyn ProductRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl CreateProduct {
    pub fn new(
        repository: Arc<dyn ProductRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            repository,
            attribute_catalog,
            product_type_catalog,
        }
    }

    /// Creates the product and returns its details. The insert
    /// commits before enrichment runs, so enrichment is
    /// best-effort: on catalog failure the committed product is
    /// returned with attribute display details omitted rather
    /// than failing a committed write. The mode needs no such
    /// degradation decision: a freshly created product cannot
    /// have variants yet, so Simple is authoritative here and
    /// no variant load is attempted for the response.
    pub async fn execute(
        &self,
        command: CreateProductCommand,
    ) -> Result<ProductDetails, CreateProductError> {
        let snapshot = self
            .product_type_catalog
            .product_type_snapshot(command.product_type_id)
            .await
            .map_err(CreateProductError::UnexpectedProductTypeCatalog)?
            .ok_or(CreateProductError::ProductTypeNotFound)?;

        if !snapshot.status.is_active() {
            return Err(CreateProductError::ProductTypeNotActive);
        }

        // Phase C: the product binds to the product type's current
        // published (sealed) axis configuration version. The
        // repository re-verifies under the product type row lock
        // (the same lock publication takes) that this version is
        // still the current one; a version published in between
        // rejects the creation deterministically.
        let axis_config_version_id = snapshot
            .current_axis_config_version_id
            .ok_or(CreateProductError::ProductTypeAxisConfigNotPublished)?;

        let required_product_level_ids: HashSet<AttributeId> = snapshot
            .attributes
            .iter()
            .filter(|link| link.is_required && !link.is_variant_axis)
            .map(|link| link.attribute_id)
            .collect();

        let allowed_attribute_ids: HashSet<AttributeId> = snapshot
            .attributes
            .into_iter()
            .map(|link| link.attribute_id)
            .collect();

        let mut product = Product::create(
            ProductId::new(),
            command.title_fa,
            command.title_en,
            command.slug,
            command.description,
            command.product_type_id,
            axis_config_version_id,
            Utc::now(),
        )?;

        product.set_categories(command.category_ids);
        product.change_price(command.price_minor, command.currency)?;
        product.change_stock_quantity(command.stock_quantity)?;

        let images = command
            .images
            .into_iter()
            .map(|input| ProductImage::new(input.url, input.alt_text))
            .collect::<Result<Vec<_>, _>>()?;
        product.set_images(images)?;

        // Fail fast on missing required attributes (a product-type
        // policy) before spending cross-feature validation calls on
        // values that would be rejected anyway.
        let provided_attribute_ids: HashSet<AttributeId> = command
            .attribute_values
            .iter()
            .map(|input| input.attribute_id)
            .collect();

        if !required_product_level_ids.is_subset(&provided_attribute_ids) {
            return Err(CreateProductError::RequiredAttributesMissing);
        }

        let attribute_values = build_product_attribute_values(
            self.attribute_catalog.as_ref(),
            command.attribute_values,
            &allowed_attribute_ids,
        )
        .await?;

        let provided_attribute_ids: HashSet<AttributeId> = attribute_values
            .iter()
            .map(|value| value.attribute_id())
            .collect();

        if !required_product_level_ids.is_subset(&provided_attribute_ids) {
            return Err(CreateProductError::RequiredAttributesMissing);
        }

        for value in attribute_values {
            product.add_attribute_value(value)?;
        }

        self.repository.insert(product.clone()).await?;

        Ok(ProductDetails::from_product_degraded(product, self.attribute_catalog.as_ref()).await)
    }
}

pub struct CreateProductCommand {
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub product_type_id: ProductTypeId,
    pub category_ids: Vec<CategoryId>,
    pub price_minor: i64,
    pub currency: String,
    pub stock_quantity: i64,
    pub images: Vec<ProductImageInput>,
    pub attribute_values: Vec<ProductAttributeValueInput>,
}

#[derive(Debug, Error)]
pub enum CreateProductError {
    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error(transparent)]
    AttributeValue(#[from] ProductAttributeValueValidationError),

    #[error("Product slug already exists")]
    DuplicateSlug,

    #[error("Product category was not found")]
    CategoryNotFound,

    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Product type is not active")]
    ProductTypeNotActive,

    #[error("Product type has no published axis configuration version")]
    ProductTypeAxisConfigNotPublished,

    #[error("Product type axis configuration changed during product creation")]
    ProductTypeAxisConfigChanged,

    #[error("Required attributes are missing for this product type")]
    RequiredAttributesMissing,

    #[error("Unexpected error while loading product type")]
    UnexpectedProductTypeCatalog(#[source] ProductTypeCatalogError),

    #[error("Unexpected error during product creation: {0}")]
    Unexpected(#[source] ProductRepositoryError),
}

impl From<ProductRepositoryError> for CreateProductError {
    fn from(error: ProductRepositoryError) -> Self {
        match error {
            ProductRepositoryError::DuplicateSlug => Self::DuplicateSlug,
            ProductRepositoryError::CategoryNotFound => Self::CategoryNotFound,
            ProductRepositoryError::ProductTypeNotFound => Self::ProductTypeNotFound,
            ProductRepositoryError::ProductTypeNotActive => Self::ProductTypeNotActive,
            ProductRepositoryError::ProductTypeAxisConfigNotPublished => {
                Self::ProductTypeAxisConfigNotPublished
            }
            ProductRepositoryError::ProductTypeAxisConfigChanged => {
                Self::ProductTypeAxisConfigChanged
            }
            ProductRepositoryError::RequiredAttributesMissing => Self::RequiredAttributesMissing,
            // Transaction-time revalidation failures surface with
            // the same codes as pre-transaction catalog validation.
            ProductRepositoryError::AttributeNotAllowedForProductType => Self::AttributeValue(
                ProductAttributeValueValidationError::AttributeNotAllowedForProductType,
            ),
            ProductRepositoryError::AttributeNotFound => {
                Self::AttributeValue(ProductAttributeValueValidationError::AttributeNotFound)
            }
            ProductRepositoryError::AttributeNotActive => {
                Self::AttributeValue(ProductAttributeValueValidationError::AttributeNotActive)
            }
            ProductRepositoryError::AttributeOptionNotFound => {
                Self::AttributeValue(ProductAttributeValueValidationError::AttributeOptionNotFound)
            }
            ProductRepositoryError::AttributeOptionNotActive => {
                Self::AttributeValue(ProductAttributeValueValidationError::AttributeOptionNotActive)
            }
            other => Self::Unexpected(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::product::application::{
            MockAttributeCatalog, MockProductRepository, MockProductTypeCatalog, ProductMode,
            ports::{
                AttributeCatalogError, AttributeValueRejection, ProductRepositoryError,
                ProductTypeAttributeLink, ProductTypeSnapshot, ProductTypeStatus,
                ValidatedAttributeValue,
            },
        },
        shared::kernel::{AttributeId, ProductTypeAxisConfigVersionId, ProductTypeId},
    };

    fn active_product_type_catalog(attribute_ids: Vec<AttributeId>) -> MockProductTypeCatalog {
        active_product_type_catalog_with_version(
            attribute_ids,
            Some(ProductTypeAxisConfigVersionId::new()),
        )
    }

    fn active_product_type_catalog_with_version(
        attribute_ids: Vec<AttributeId>,
        current_axis_config_version_id: Option<ProductTypeAxisConfigVersionId>,
    ) -> MockProductTypeCatalog {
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
                    current_axis_config_version_id,
                }))
            });
        catalog
    }

    fn command(attribute_values: Vec<ProductAttributeValueInput>) -> CreateProductCommand {
        CreateProductCommand {
            title_fa: "گوشی هوشمند".to_owned(),
            title_en: "Smartphone".to_owned(),
            slug: "smartphone".to_owned(),
            description: None,
            product_type_id: ProductTypeId::new(),
            category_ids: Vec::new(),
            price_minor: 0,
            currency: "IRR".to_owned(),
            stock_quantity: 0,
            images: Vec::new(),
            attribute_values,
        }
    }

    #[tokio::test]
    async fn should_create_product_without_attribute_values() {
        let mut repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();
        // An empty attribute list does not need a catalog call.

        repository.expect_insert().times(1).returning(|product| {
            assert!(product.attribute_values().is_empty());
            Ok(())
        });

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(Vec::new())),
        );

        let result = use_case.execute(command(Vec::new())).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_create_product_with_validated_attribute_values() {
        let attribute_id = AttributeId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        attribute_catalog
            .expect_validate_attribute_values()
            .times(1)
            .returning(|candidates| {
                assert_eq!(candidates.len(), 1);
                Ok(vec![Ok(ValidatedAttributeValue::FreeValue(
                    "18 months warranty".to_owned(),
                ))])
            });

        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Ok(Default::default()));

        repository.expect_insert().times(1).returning(|product| {
            assert_eq!(product.attribute_values().len(), 1);
            assert_eq!(
                product.attribute_values()[0].value(),
                Some("18 months warranty")
            );
            Ok(())
        });

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(command(vec![ProductAttributeValueInput::with_value(
                attribute_id,
                "18 months warranty",
            )]))
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_succeed_with_degraded_details_when_catalog_fails_after_insert() {
        // The insert commits, then the catalog fails while
        // resolving display details for the response. Creation
        // must still succeed with the committed product, degraded
        // attribute details, and an authoritative Simple mode (a
        // new product cannot have variants yet).
        let attribute_id = AttributeId::new();

        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        attribute_catalog
            .expect_validate_attribute_values()
            .times(1)
            .returning(|_| {
                Ok(vec![Ok(ValidatedAttributeValue::FreeValue(
                    "18 months warranty".to_owned(),
                ))])
            });

        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Err(AttributeCatalogError::Storage("catalog unavailable".into())));

        repository.expect_insert().times(1).returning(|product| {
            assert_eq!(product.attribute_values().len(), 1);
            Ok(())
        });

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let details = use_case
            .execute(command(vec![ProductAttributeValueInput::with_value(
                attribute_id,
                "18 months warranty",
            )]))
            .await
            .expect("committed insert must not fail on enrichment");

        assert_eq!(details.title_en.as_str(), "Smartphone");
        assert_eq!(details.mode, ProductMode::Simple);
        assert!(details.attributes.is_empty());
        assert!(details.variants.is_empty());
    }

    #[tokio::test]
    async fn should_return_attribute_not_found_when_attribute_does_not_exist() {
        let repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        attribute_catalog
            .expect_validate_attribute_values()
            .times(1)
            .returning(|_| Ok(vec![Err(AttributeValueRejection::AttributeNotFound)]));

        let attribute_id = AttributeId::new();

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );

        let result = use_case
            .execute(command(vec![ProductAttributeValueInput::with_value(
                attribute_id,
                "18 months warranty",
            )]))
            .await;

        assert!(matches!(
            result,
            Err(CreateProductError::AttributeValue(
                ProductAttributeValueValidationError::AttributeNotFound
            ))
        ));
    }

    #[tokio::test]
    async fn should_batch_validate_free_and_option_values_preserving_order() {
        use crate::shared::kernel::AttributeOptionId;

        let first_attribute_id = AttributeId::new();
        let second_attribute_id = AttributeId::new();
        let option_id = AttributeOptionId::new();
        let mut repository = MockProductRepository::new();
        let mut attribute_catalog = MockAttributeCatalog::new();

        attribute_catalog
            .expect_validate_attribute_values()
            .times(1)
            .returning(move |candidates| {
                assert_eq!(candidates.len(), 2);
                assert_eq!(candidates[0].0, first_attribute_id);
                assert_eq!(candidates[1].0, second_attribute_id);
                Ok(vec![
                    Ok(ValidatedAttributeValue::FreeValue("18".to_owned())),
                    Ok(ValidatedAttributeValue::OptionValue(option_id)),
                ])
            });

        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Ok(Default::default()));

        repository
            .expect_insert()
            .times(1)
            .returning(move |product| {
                assert_eq!(product.attribute_values().len(), 2);
                assert_eq!(
                    product.attribute_values()[0].attribute_id(),
                    first_attribute_id
                );
                assert_eq!(product.attribute_values()[0].value(), Some("18"));
                assert_eq!(
                    product.attribute_values()[1].attribute_id(),
                    second_attribute_id
                );
                assert_eq!(product.attribute_values()[1].option_id(), Some(option_id));
                Ok(())
            });

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(vec![
                first_attribute_id,
                second_attribute_id,
            ])),
        );
        let result = use_case
            .execute(command(vec![
                ProductAttributeValueInput::with_value(first_attribute_id, "18"),
                ProductAttributeValueInput::with_option(second_attribute_id, option_id),
            ]))
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_reject_duplicate_attribute_values_before_catalog_call() {
        let id = AttributeId::new();
        let repository = MockProductRepository::new();
        let catalog = MockAttributeCatalog::new();
        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(catalog),
            Arc::new(active_product_type_catalog(vec![id])),
        );

        let result = use_case
            .execute(command(vec![
                ProductAttributeValueInput::with_value(id, "first"),
                ProductAttributeValueInput::with_value(id, "second"),
            ]))
            .await;

        assert!(matches!(
            result,
            Err(CreateProductError::AttributeValue(
                ProductAttributeValueValidationError::Domain(ProductError::DuplicateAttributeValue)
            ))
        ));
    }

    #[tokio::test]
    async fn should_map_catalog_storage_failure_to_unexpected_validation_error() {
        let mut repository = MockProductRepository::new();
        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_validate_attribute_values()
            .times(1)
            .returning(|_| {
                Err(AttributeCatalogError::Storage(
                    "database unavailable".into(),
                ))
            });
        repository.expect_insert().times(0);

        let attribute_id = AttributeId::new();

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(catalog),
            Arc::new(active_product_type_catalog(vec![attribute_id])),
        );
        let result = use_case
            .execute(command(vec![ProductAttributeValueInput::with_value(
                attribute_id,
                "text",
            )]))
            .await;

        assert!(matches!(
            result,
            Err(CreateProductError::AttributeValue(
                ProductAttributeValueValidationError::Unexpected(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_duplicate_slug_when_slug_already_exists() {
        let mut repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_insert()
            .times(1)
            .returning(|_| Err(ProductRepositoryError::DuplicateSlug));

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(Vec::new())),
        );

        let result = use_case.execute(command(Vec::new())).await;

        assert!(matches!(result, Err(CreateProductError::DuplicateSlug)));
    }
    #[tokio::test]
    async fn should_return_product_type_not_found_when_type_does_not_exist() {
        let repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(product_type_catalog),
        );

        let result = use_case.execute(command(Vec::new())).await;

        assert!(matches!(
            result,
            Err(CreateProductError::ProductTypeNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_product_type_not_active_when_type_is_a_draft() {
        let repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(1)
            .returning(|_| {
                Ok(Some(ProductTypeSnapshot {
                    status: ProductTypeStatus::Draft,
                    attributes: Vec::new(),
                    current_axis_config_version_id: None,
                }))
            });

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(product_type_catalog),
        );

        let result = use_case.execute(command(Vec::new())).await;

        assert!(matches!(
            result,
            Err(CreateProductError::ProductTypeNotActive)
        ));
    }

    #[tokio::test]
    async fn should_reject_product_missing_required_attribute() {
        let repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        let required_attribute_id = AttributeId::new();
        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(1)
            .returning(move |_| {
                Ok(Some(ProductTypeSnapshot {
                    status: ProductTypeStatus::Active,
                    attributes: vec![ProductTypeAttributeLink {
                        attribute_id: required_attribute_id,
                        is_required: true,
                        is_variant_axis: false,
                    }],
                    current_axis_config_version_id: Some(ProductTypeAxisConfigVersionId::new()),
                }))
            });

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(product_type_catalog),
        );

        let result = use_case.execute(command(Vec::new())).await;

        assert!(matches!(
            result,
            Err(CreateProductError::RequiredAttributesMissing)
        ));
    }

    #[tokio::test]
    async fn should_bind_the_new_product_to_the_snapshot_axis_config_version() {
        let version_id = ProductTypeAxisConfigVersionId::new();
        let mut repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_insert()
            .times(1)
            .returning(move |product| {
                assert_eq!(
                    product.axis_config_version_id(),
                    version_id,
                    "the product must be built with the version the snapshot published"
                );
                Ok(())
            });

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog_with_version(
                Vec::new(),
                Some(version_id),
            )),
        );

        let result = use_case.execute(command(Vec::new())).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_not_published_when_type_has_no_current_axis_config_version() {
        let repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog_with_version(Vec::new(), None)),
        );

        let result = use_case.execute(command(Vec::new())).await;

        assert!(
            matches!(
                result,
                Err(CreateProductError::ProductTypeAxisConfigNotPublished)
            ),
            "an active type without a published version must not produce a product"
        );
    }

    #[tokio::test]
    async fn should_return_axis_config_changed_when_repository_rejects_a_stale_version() {
        let mut repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        repository
            .expect_insert()
            .times(1)
            .returning(|_| Err(ProductRepositoryError::ProductTypeAxisConfigChanged));

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(Vec::new())),
        );

        let result = use_case.execute(command(Vec::new())).await;

        assert!(matches!(
            result,
            Err(CreateProductError::ProductTypeAxisConfigChanged)
        ));
    }

    #[tokio::test]
    async fn should_reject_attribute_not_linked_to_product_type() {
        let repository = MockProductRepository::new();
        let attribute_catalog = MockAttributeCatalog::new();

        let use_case = CreateProduct::new(
            Arc::new(repository),
            Arc::new(attribute_catalog),
            Arc::new(active_product_type_catalog(Vec::new())),
        );

        let result = use_case
            .execute(command(vec![ProductAttributeValueInput::with_value(
                AttributeId::new(),
                "18 months warranty",
            )]))
            .await;

        assert!(matches!(
            result,
            Err(CreateProductError::AttributeValue(
                ProductAttributeValueValidationError::AttributeNotAllowedForProductType
            ))
        ));
    }
}
