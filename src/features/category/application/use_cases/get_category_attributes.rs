use std::sync::Arc;

use thiserror::Error;

use crate::features::category::{
    application::{
        AttributeCatalog, AttributeCatalogError, CategoryAttributeDetails, CategoryFilterRepository,
        CategoryFilterRepositoryError, CategoryRepository, CategoryRepositoryError,
    },
    domain::CategoryId,
};

pub struct GetCategoryAttributes {
    repository: Arc<dyn CategoryRepository>,
    filter_repository: Arc<dyn CategoryFilterRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl GetCategoryAttributes {
    pub fn new(
        repository: Arc<dyn CategoryRepository>,
        filter_repository: Arc<dyn CategoryFilterRepository>,
        attribute_catalog: Arc<dyn AttributeCatalog>,
    ) -> Self {
        Self {
            repository,
            filter_repository,
            attribute_catalog,
        }
    }

    /// Returns the category's explicitly configured filter attributes
    /// in configured order, resolved through the storefront
    /// (active-only) read contract. Configured attributes that are no
    /// longer active are skipped. The category's informational product
    /// type association never participates in this resolution.
    pub async fn execute(
        &self,
        category_id: CategoryId,
    ) -> Result<Vec<CategoryAttributeDetails>, GetCategoryAttributesError> {
        self.repository
            .find_by_id(category_id)
            .await
            .map_err(GetCategoryAttributesError::Unexpected)?
            .ok_or(GetCategoryAttributesError::CategoryNotFound)?;

        let filters = self
            .filter_repository
            .list_filters(category_id)
            .await
            .map_err(GetCategoryAttributesError::FilterStorage)?;

        if filters.is_empty() {
            return Ok(Vec::new());
        }

        let attribute_ids: Vec<_> = filters
            .iter()
            .map(|entry| entry.attribute_id)
            .collect();

        let details = self
            .attribute_catalog
            .active_attribute_details(&attribute_ids)
            .await
            .map_err(GetCategoryAttributesError::AttributeCatalogUnavailable)?;

        Ok(filters
            .iter()
            .filter_map(|entry| details.get(&entry.attribute_id).cloned())
            .collect())
    }
}

#[derive(Debug, Error)]
pub enum GetCategoryAttributesError {
    #[error("Category not found")]
    CategoryNotFound,

    #[error("Unexpected error while loading category")]
    Unexpected(#[source] CategoryRepositoryError),

    #[error("Failed to load category filters")]
    FilterStorage(#[source] CategoryFilterRepositoryError),

    #[error("Failed to load attribute details")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use mockall::predicate::eq;

    use super::*;
    use crate::{
        features::category::{
            application::{
                CategoryFilterEntry, MockAttributeCatalog, MockCategoryFilterRepository,
                MockCategoryRepository,
            },
            domain::Category,
        },
        shared::kernel::AttributeId,
    };

    fn category() -> Category {
        Category::create(
            "الکترونیک",
            "Electronics",
            "electronics",
            None,
            1,
            None,
            None,
        )
        .unwrap()
    }

    fn details(attribute_id: AttributeId, code: &str) -> CategoryAttributeDetails {
        CategoryAttributeDetails {
            attribute_id,
            code: code.to_owned(),
            title_fa: code.to_owned(),
            title_en: code.to_owned(),
            data_type: "text".to_owned(),
            unit: None,
            options: Vec::new(),
        }
    }

    #[tokio::test]
    async fn should_return_empty_list_when_category_has_no_filters() {
        let category = category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let mut filter_repository = MockCategoryFilterRepository::new();
        filter_repository
            .expect_list_filters()
            .with(eq(category_id))
            .times(1)
            .returning(|_| Ok(Vec::new()));

        let use_case = GetCategoryAttributes::new(
            Arc::new(repository),
            Arc::new(filter_repository),
            Arc::new(MockAttributeCatalog::new()),
        );

        let result = use_case.execute(category_id).await;

        assert_eq!(result.unwrap(), Vec::new());
    }

    #[tokio::test]
    async fn should_return_configured_order_and_skip_inactive_attributes() {
        let category = category();
        let category_id = category.id();
        let first_id = AttributeId::new();
        let second_id = AttributeId::new();
        let inactive_id = AttributeId::new();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let filters = vec![
            CategoryFilterEntry {
                attribute_id: first_id,
                sort_order: 1,
            },
            CategoryFilterEntry {
                attribute_id: second_id,
                sort_order: 2,
            },
            CategoryFilterEntry {
                attribute_id: inactive_id,
                sort_order: 3,
            },
        ];

        let mut filter_repository = MockCategoryFilterRepository::new();
        filter_repository
            .expect_list_filters()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(filters.clone()));

        let mut attribute_catalog = MockAttributeCatalog::new();
        attribute_catalog
            .expect_active_attribute_details()
            .with(eq(vec![first_id, second_id, inactive_id]))
            .times(1)
            .returning(move |_| {
                Ok(HashMap::from([
                    (first_id, details(first_id, "first")),
                    (second_id, details(second_id, "second")),
                ]))
            });

        let use_case = GetCategoryAttributes::new(
            Arc::new(repository),
            Arc::new(filter_repository),
            Arc::new(attribute_catalog),
        );

        let result = use_case.execute(category_id).await.unwrap();

        assert_eq!(result.len(), 2);
        assert_eq!(result[0].code, "first");
        assert_eq!(result[1].code, "second");
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_does_not_exist() {
        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = GetCategoryAttributes::new(
            Arc::new(repository),
            Arc::new(MockCategoryFilterRepository::new()),
            Arc::new(MockAttributeCatalog::new()),
        );

        let result = use_case.execute(CategoryId::new()).await;

        assert!(matches!(
            result,
            Err(GetCategoryAttributesError::CategoryNotFound)
        ));
    }
}
