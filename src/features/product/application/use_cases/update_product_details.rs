use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product::{
        application::{
            ProductDetails, ProductImageInput, attach_enriched_variants_degraded,
            ports::{
                AttributeCatalog, ProductRepository, ProductRepositoryError, ProductTypeCatalog,
                ProductTypeCatalogError, ProductVariantRepository,
            },
        },
        domain::{ProductError, ProductId, ProductImage},
    },
    shared::{
        kernel::{AttributeId, CategoryId},
        patch::FieldPatch,
    },
};

pub struct UpdateProductDetails {
    repository: Arc<dyn ProductRepository>,
    variant_repository: Arc<dyn ProductVariantRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl UpdateProductDetails {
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
        command: UpdateProductDetailsCommand,
    ) -> Result<ProductDetails, UpdateProductDetailsError> {
        let mut product = self
            .repository
            .find_by_id(command.id)
            .await
            .map_err(UpdateProductDetailsError::Unexpected)?
            .ok_or(UpdateProductDetailsError::ProductNotFound)?;

        if let Some(title_fa) = command.title_fa {
            product.change_title_fa(title_fa)?;
        }

        if let Some(title_en) = command.title_en {
            product.change_title_en(title_en)?;
        }

        if let Some(slug) = command.slug {
            product.change_slug(slug)?;
        }

        if let Some(description) = command.description.into_change() {
            product.change_description(description)?;
        }

        if let Some(categories) = command.categories.into_change() {
            product.set_categories(categories.unwrap_or_default());
        }

        if command.price_minor.is_some() || command.currency.is_some() {
            product.change_price(
                command.price_minor.unwrap_or_else(|| product.price_minor()),
                command
                    .currency
                    .unwrap_or_else(|| product.currency().to_owned()),
            )?;
        }

        if let Some(stock_quantity) = command.stock_quantity {
            product.change_stock_quantity(stock_quantity)?;
        }

        if let Some(images) = command.images {
            let images = images
                .into_iter()
                .map(|input| ProductImage::new(input.url, input.alt_text))
                .collect::<Result<Vec<_>, _>>()?;
            product.set_images(images)?;
        }

        let snapshot = self
            .product_type_catalog
            .product_type_snapshot(product.product_type_id())
            .await
            .map_err(UpdateProductDetailsError::UnexpectedProductTypeCatalog)?
            .ok_or(UpdateProductDetailsError::ProductTypeNotFound)?;

        let variant_axis_ids: Vec<AttributeId> = snapshot
            .attributes
            .iter()
            .filter(|link| link.is_variant_axis)
            .map(|link| link.attribute_id)
            .collect();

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
                ProductRepositoryError::NotFound => UpdateProductDetailsError::ProductNotFound,
                ProductRepositoryError::ProductIsVariable => {
                    UpdateProductDetailsError::ProductIsVariable
                }
                ProductRepositoryError::DuplicateSlug => UpdateProductDetailsError::DuplicateSlug,
                ProductRepositoryError::CategoryNotFound => {
                    UpdateProductDetailsError::CategoryNotFound
                }
                ProductRepositoryError::Conflict => {
                    UpdateProductDetailsError::ConcurrentModification
                }
                other => UpdateProductDetailsError::Unexpected(other),
            })?;

        // The update has committed; enriching the response is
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

pub struct UpdateProductDetailsCommand {
    pub id: ProductId,
    pub title_fa: Option<String>,
    pub title_en: Option<String>,
    pub slug: Option<String>,
    pub description: FieldPatch<String>,
    /// `Unchanged`: keep the current memberships. `Clear`: remove
    /// all memberships. `Set(ids)`: replace memberships exactly.
    pub categories: FieldPatch<Vec<CategoryId>>,
    pub price_minor: Option<i64>,
    pub currency: Option<String>,
    pub stock_quantity: Option<i64>,
    pub images: Option<Vec<ProductImageInput>>,
}

#[derive(Debug, Error)]
pub enum UpdateProductDetailsError {
    #[error("Product not found")]
    ProductNotFound,

    #[error("Product slug already exists")]
    DuplicateSlug,

    #[error("Product category was not found")]
    CategoryNotFound,

    #[error(
        "Product has variants; product-level price, stock, currency, and axis values are locked"
    )]
    ProductIsVariable,

    #[error("Product type was not found")]
    ProductTypeNotFound,

    #[error("Unexpected error while loading product type")]
    UnexpectedProductTypeCatalog(#[source] ProductTypeCatalogError),

    #[error("Product was modified concurrently")]
    ConcurrentModification,

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Unexpected error during product update")]
    Unexpected(#[source] ProductRepositoryError),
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
                AttributeCatalogError, ProductRepositoryError, ProductTypeSnapshot,
                ProductTypeStatus, ProductVariantRepositoryError,
            },
        },
        domain::{Product, ProductAttributeValue},
    };
    use crate::shared::kernel::{ProductTypeAxisConfigVersionId, ProductTypeId};

    fn active_snapshot() -> ProductTypeSnapshot {
        ProductTypeSnapshot {
            status: ProductTypeStatus::Active,
            attributes: Vec::new(),
            current_axis_config_version_id: Some(ProductTypeAxisConfigVersionId::new()),
        }
    }

    fn product() -> Product {
        Product::create(
            ProductId::new(),
            "گوشی هوشمند",
            "Smartphone",
            "smartphone",
            Some("A smartphone".to_owned()),
            ProductTypeId::new(),
            ProductTypeAxisConfigVersionId::new(),
            Utc::now(),
        )
        .unwrap()
    }

    fn command(id: ProductId) -> UpdateProductDetailsCommand {
        UpdateProductDetailsCommand {
            id,
            title_fa: None,
            title_en: None,
            slug: None,
            description: FieldPatch::Unchanged,
            categories: FieldPatch::Unchanged,
            price_minor: None,
            currency: None,
            stock_quantity: None,
            images: None,
        }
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
    async fn should_clear_description_when_null_is_provided() {
        let product = product();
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
                assert_eq!(product.description(), None);
                Ok((product, false))
            });

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(0..)
            .returning(|_| Ok(Some(active_snapshot())));

        let use_case = UpdateProductDetails::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(product_type_catalog),
        );

        let mut command = command(product_id);
        command.description = FieldPatch::Clear;

        let result = use_case.execute(command).await;

        let updated = result.expect("Product details should be updated");
        assert_eq!(updated.description, None);
    }

    #[tokio::test]
    async fn should_succeed_with_variable_mode_when_enrichment_fails_after_commit() {
        // The product is Variable (the update transaction
        // reports variant existence read under the product row
        // lock). Both post-commit enrichment steps
        // fail: the catalog while resolving attribute details,
        // and the variant load itself. The update must still
        // succeed, committed fields must be preserved, nested
        // details degrade, and mode must stay Variable — never
        // falsely Simple just because the embedded list is empty.
        let mut product = product();
        product
            .add_attribute_value(
                ProductAttributeValue::with_value(AttributeId::new(), "18").unwrap(),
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
            .returning(|product, _axis_ids| {
                assert_eq!(product.title_en().as_str(), "Renamed phone");
                Ok((product, true))
            });

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(1)
            .returning(|_| Ok(Some(active_snapshot())));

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

        let mut attribute_catalog = MockAttributeCatalog::new();
        attribute_catalog
            .expect_attribute_details()
            .times(1)
            .returning(|_| Err(AttributeCatalogError::Storage("catalog unavailable".into())));

        let use_case = UpdateProductDetails::new(
            Arc::new(repository),
            Arc::new(variant_repository),
            Arc::new(attribute_catalog),
            Arc::new(product_type_catalog),
        );

        let mut command = command(product_id);
        command.title_en = Some("Renamed phone".to_owned());

        let details = use_case
            .execute(command)
            .await
            .expect("committed update must not fail on enrichment");

        assert_eq!(details.id, product_id);
        assert_eq!(details.title_en.as_str(), "Renamed phone");
        assert_eq!(details.mode, ProductMode::Variable);
        assert!(
            details.attributes.is_empty(),
            "attribute display details degrade after commit"
        );
        assert!(
            details.variants.is_empty(),
            "embedded variants degrade after commit, mode stays truthful"
        );
    }

    #[tokio::test]
    async fn should_keep_description_when_missing_is_provided() {
        let product = product();
        let product_id = product.id();

        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(move |_| Ok(Some(product.clone())));

        repository
            .expect_update()
            .times(1)
            .returning(|product, _axis_ids| {
                assert_eq!(product.description(), Some("A smartphone"));
                Ok((product, false))
            });

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(0..)
            .returning(|_| Ok(Some(active_snapshot())));

        let use_case = UpdateProductDetails::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(product_type_catalog),
        );

        let result = use_case.execute(command(product_id)).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_product_not_found_when_product_does_not_exist() {
        let mut repository = MockProductRepository::new();

        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(0..)
            .returning(|_| Ok(Some(active_snapshot())));

        let use_case = UpdateProductDetails::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(product_type_catalog),
        );

        let result = use_case.execute(command(ProductId::new())).await;

        assert!(matches!(
            result,
            Err(UpdateProductDetailsError::ProductNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_concurrent_modification_when_product_was_modified() {
        let product = product();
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

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(0..)
            .returning(|_| Ok(Some(active_snapshot())));

        let use_case = UpdateProductDetails::new(
            Arc::new(repository),
            Arc::new(variant_repository_without_variants()),
            Arc::new(MockAttributeCatalog::new()),
            Arc::new(product_type_catalog),
        );

        let result = use_case.execute(command(product_id)).await;

        assert!(matches!(
            result,
            Err(UpdateProductDetailsError::ConcurrentModification)
        ));
    }
}
