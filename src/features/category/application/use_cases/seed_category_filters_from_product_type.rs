use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::category::{
        application::{
            CategoryFilterEntry, CategoryFilterRepository, CategoryFilterRepositoryError,
            CategoryRepository, CategoryRepositoryError, ProductTypeCatalog,
            ProductTypeCatalogError,
        },
        domain::CategoryId,
    },
};

pub struct SeedCategoryFiltersFromProductType {
    repository: Arc<dyn CategoryRepository>,
    filter_repository: Arc<dyn CategoryFilterRepository>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl SeedCategoryFiltersFromProductType {
    pub fn new(
        repository: Arc<dyn CategoryRepository>,
        filter_repository: Arc<dyn CategoryFilterRepository>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            repository,
            filter_repository,
            product_type_catalog,
        }
    }

    /// One-time convenience: copies the category's product type links
    /// into the category's own filter configuration. From this moment
    /// on the configuration is owned by the category and evolves
    /// independently — later link changes on the product type do not
    /// change the category's filters.
    pub async fn execute(
        &self,
        category_id: CategoryId,
    ) -> Result<(), SeedCategoryFiltersFromProductTypeError> {
        let category = self
            .repository
            .find_by_id(category_id)
            .await
            .map_err(SeedCategoryFiltersFromProductTypeError::Unexpected)?
            .ok_or(SeedCategoryFiltersFromProductTypeError::CategoryNotFound)?;

        let product_type_id = category
            .product_type_id()
            .ok_or(SeedCategoryFiltersFromProductTypeError::ProductTypeNotSet)?;

        let attribute_ids = self
            .product_type_catalog
            .product_type_attribute_ids(product_type_id)
            .await
            .map_err(SeedCategoryFiltersFromProductTypeError::CatalogUnavailable)?;

        let filters: Vec<CategoryFilterEntry> = attribute_ids
            .into_iter()
            .enumerate()
            .map(|(index, attribute_id)| CategoryFilterEntry {
                attribute_id,
                sort_order: (index + 1) as i32,
            })
            .collect();

        self.filter_repository
            .replace_filters(category_id, filters)
            .await
            .map_err(SeedCategoryFiltersFromProductTypeError::FilterStorage)?;

        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum SeedCategoryFiltersFromProductTypeError {
    #[error("Category not found")]
    CategoryNotFound,

    #[error("Category has no product type to seed filters from")]
    ProductTypeNotSet,

    #[error("Unexpected error while loading category")]
    Unexpected(#[source] CategoryRepositoryError),

    #[error("Failed to store category filters")]
    FilterStorage(#[source] CategoryFilterRepositoryError),

    #[error("Failed to load product type attributes")]
    CatalogUnavailable(#[source] ProductTypeCatalogError),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::eq;

    use super::*;
    use crate::{
        features::category::{
            application::{MockCategoryFilterRepository, MockCategoryRepository, MockProductTypeCatalog},
            domain::Category,
        },
        shared::kernel::{AttributeId, ProductTypeId},
    };

    fn category(product_type_id: Option<ProductTypeId>) -> Category {
        Category::create(
            "الکترونیک",
            "Electronics",
            "electronics",
            None,
            1,
            None,
            product_type_id,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn should_copy_product_type_links_into_filter_configuration() {
        let product_type_id = ProductTypeId::new();
        let category = category(Some(product_type_id));
        let category_id = category.id();
        let first_id = AttributeId::new();
        let second_id = AttributeId::new();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let mut product_type_catalog = MockProductTypeCatalog::new();
        product_type_catalog
            .expect_product_type_attribute_ids()
            .with(eq(product_type_id))
            .times(1)
            .returning(move |_| Ok(vec![first_id, second_id]));

        let expected_filters = vec![
            CategoryFilterEntry {
                attribute_id: first_id,
                sort_order: 1,
            },
            CategoryFilterEntry {
                attribute_id: second_id,
                sort_order: 2,
            },
        ];

        let mut filter_repository = MockCategoryFilterRepository::new();
        filter_repository
            .expect_replace_filters()
            .with(eq(category_id), eq(expected_filters))
            .times(1)
            .returning(|_, _| Ok(()));

        let use_case = SeedCategoryFiltersFromProductType::new(
            Arc::new(repository),
            Arc::new(filter_repository),
            Arc::new(product_type_catalog),
        );

        let result = use_case.execute(category_id).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_product_type_not_set_when_category_has_no_product_type() {
        let category = category(None);
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let use_case = SeedCategoryFiltersFromProductType::new(
            Arc::new(repository),
            Arc::new(MockCategoryFilterRepository::new()),
            Arc::new(MockProductTypeCatalog::new()),
        );

        let result = use_case.execute(category_id).await;

        assert!(matches!(
            result,
            Err(SeedCategoryFiltersFromProductTypeError::ProductTypeNotSet)
        ));
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_does_not_exist() {
        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = SeedCategoryFiltersFromProductType::new(
            Arc::new(repository),
            Arc::new(MockCategoryFilterRepository::new()),
            Arc::new(MockProductTypeCatalog::new()),
        );

        let result = use_case.execute(CategoryId::new()).await;

        assert!(matches!(
            result,
            Err(SeedCategoryFiltersFromProductTypeError::CategoryNotFound)
        ));
    }
}
