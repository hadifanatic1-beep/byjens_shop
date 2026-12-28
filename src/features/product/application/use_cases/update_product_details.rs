use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::product::{
        application::{
            ProductDetails, ProductImageInput,
            ports::{
                AttributeCatalog, AttributeCatalogError, ProductRepository, ProductRepositoryError,
                ProductTypeCatalog, ProductTypeCatalogError,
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
    attribute_catalog: Arc<dyn AttributeCatalog>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl UpdateProductDetails {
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

        let updated = self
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

        ProductDetails::from_product(updated, self.attribute_catalog.as_ref())
            .await
            .map_err(UpdateProductDetailsError::AttributeDetailsUnavailable)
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

    #[error("Failed to load attribute details")]
    AttributeDetailsUnavailable(#[source] AttributeCatalogError),
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use mockall::predicate::eq;

    use super::*;
    use crate::features::product::{
        application::{
            MockAttributeCatalog, MockProductRepository, MockProductTypeCatalog,
            ports::{ProductRepositoryError, ProductTypeSnapshot, ProductTypeStatus},
        },
        domain::Product,
    };
    use crate::shared::kernel::ProductTypeId;

    fn active_snapshot() -> ProductTypeSnapshot {
        ProductTypeSnapshot {
            status: ProductTypeStatus::Active,
            attributes: Vec::new(),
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
                Ok(product)
            });

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(0..)
            .returning(|_| Ok(Some(active_snapshot())));

        let use_case = UpdateProductDetails::new(
            Arc::new(repository),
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
                Ok(product)
            });

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_snapshot()
            .times(0..)
            .returning(|_| Ok(Some(active_snapshot())));

        let use_case = UpdateProductDetails::new(
            Arc::new(repository),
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
