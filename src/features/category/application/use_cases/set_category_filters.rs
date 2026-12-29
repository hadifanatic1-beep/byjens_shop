use std::{collections::HashSet, sync::Arc};

use thiserror::Error;

use crate::{
    features::category::{
        application::{
            AttributeCatalog, AttributeCatalogError, AttributeCatalogStatus,
            CategoryAttributeDetails, CategoryFilterEntry, CategoryFilterRepository,
            CategoryFilterRepositoryError, CategoryRepository, CategoryRepositoryError,
        },
        domain::CategoryId,
    },
    shared::kernel::AttributeId,
};

pub struct SetCategoryFiltersCommand {
    pub category_id: CategoryId,
    pub attribute_ids: Vec<AttributeId>,
}

pub struct SetCategoryFilters {
    repository: Arc<dyn CategoryRepository>,
    filter_repository: Arc<dyn CategoryFilterRepository>,
    attribute_catalog: Arc<dyn AttributeCatalog>,
}

impl SetCategoryFilters {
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

    /// Replaces the category's whole filter configuration with the
    /// given attributes, in the given order. Every attribute must
    /// exist and be active. Returns the resolved storefront filter
    /// definitions in the new configuration order.
    pub async fn execute(
        &self,
        command: SetCategoryFiltersCommand,
    ) -> Result<Vec<CategoryAttributeDetails>, SetCategoryFiltersError> {
        let mut seen = HashSet::new();
        for attribute_id in &command.attribute_ids {
            if !seen.insert(*attribute_id) {
                return Err(SetCategoryFiltersError::DuplicateAttributeIds);
            }
        }

        self.repository
            .find_by_id(command.category_id)
            .await
            .map_err(SetCategoryFiltersError::Unexpected)?
            .ok_or(SetCategoryFiltersError::CategoryNotFound)?;

        if !command.attribute_ids.is_empty() {
            let snapshots = self
                .attribute_catalog
                .attribute_snapshots(&command.attribute_ids)
                .await
                .map_err(SetCategoryFiltersError::AttributeCatalogUnavailable)?;

            for attribute_id in &command.attribute_ids {
                let snapshot = snapshots
                    .get(attribute_id)
                    .ok_or(SetCategoryFiltersError::AttributeNotFound)?;

                if snapshot.status != AttributeCatalogStatus::Active {
                    return Err(SetCategoryFiltersError::AttributeNotActive);
                }
                if snapshot.data_type != "select" {
                    return Err(SetCategoryFiltersError::UnsupportedAttributeType);
                }
            }
        }

        let filters: Vec<CategoryFilterEntry> = command
            .attribute_ids
            .iter()
            .enumerate()
            .map(|(index, attribute_id)| CategoryFilterEntry {
                attribute_id: *attribute_id,
                sort_order: (index + 1) as i32,
            })
            .collect();

        self.filter_repository
            .replace_filters(command.category_id, filters.clone())
            .await
            .map_err(SetCategoryFiltersError::FilterStorage)?;

        if command.attribute_ids.is_empty() {
            return Ok(Vec::new());
        }

        let details = self
            .attribute_catalog
            .active_attribute_details(&command.attribute_ids)
            .await
            .map_err(SetCategoryFiltersError::AttributeCatalogUnavailable)?;

        Ok(filters
            .iter()
            .filter_map(|entry| details.get(&entry.attribute_id).cloned())
            .collect())
    }
}

#[derive(Debug, Error)]
pub enum SetCategoryFiltersError {
    #[error("Category not found")]
    CategoryNotFound,

    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error("Attribute is not active")]
    AttributeNotActive,

    #[error("Attribute type is not supported as a category filter")]
    UnsupportedAttributeType,

    #[error("Duplicate attributes in filter list")]
    DuplicateAttributeIds,

    #[error("Unexpected error while loading category")]
    Unexpected(#[source] CategoryRepositoryError),

    #[error("Failed to store category filters")]
    FilterStorage(#[source] CategoryFilterRepositoryError),

    #[error("Failed to load attributes")]
    AttributeCatalogUnavailable(#[source] AttributeCatalogError),
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use mockall::predicate::eq;

    use super::*;
    use crate::features::category::{
        application::{
            AttributeCatalogSnapshot, MockAttributeCatalog, MockCategoryFilterRepository,
            MockCategoryRepository,
        },
        domain::Category,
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

    fn details(attribute_id: AttributeId) -> CategoryAttributeDetails {
        CategoryAttributeDetails {
            attribute_id,
            code: "color".to_owned(),
            title_fa: "رنگ".to_owned(),
            title_en: "Color".to_owned(),
            data_type: "select".to_owned(),
            unit: None,
            options: Vec::new(),
        }
    }

    fn catalog_with_snapshots(
        snapshots: HashMap<AttributeId, AttributeCatalogSnapshot>,
        details_map: HashMap<AttributeId, CategoryAttributeDetails>,
    ) -> MockAttributeCatalog {
        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_snapshots()
            .times(1)
            .returning(move |_| Ok(snapshots.clone()));
        catalog
            .expect_active_attribute_details()
            .times(1)
            .returning(move |_| Ok(details_map.clone()));
        catalog
    }

    #[tokio::test]
    async fn should_replace_filters_in_given_order() {
        let category = category();
        let category_id = category.id();
        let first_id = AttributeId::new();
        let second_id = AttributeId::new();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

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

        let catalog = catalog_with_snapshots(
            HashMap::from([
                (
                    first_id,
                    AttributeCatalogSnapshot {
                        status: AttributeCatalogStatus::Active,
                        data_type: "select".to_owned(),
                    },
                ),
                (
                    second_id,
                    AttributeCatalogSnapshot {
                        status: AttributeCatalogStatus::Active,
                        data_type: "select".to_owned(),
                    },
                ),
            ]),
            HashMap::from([
                (first_id, details(first_id)),
                (second_id, details(second_id)),
            ]),
        );

        let use_case = SetCategoryFilters::new(
            Arc::new(repository),
            Arc::new(filter_repository),
            Arc::new(catalog),
        );

        let result = use_case
            .execute(SetCategoryFiltersCommand {
                category_id,
                attribute_ids: vec![first_id, second_id],
            })
            .await
            .unwrap();

        assert_eq!(result.len(), 2);
        assert_eq!(result[0].attribute_id, first_id);
        assert_eq!(result[1].attribute_id, second_id);
    }

    #[tokio::test]
    async fn should_reject_duplicate_attribute_ids() {
        let use_case = SetCategoryFilters::new(
            Arc::new(MockCategoryRepository::new()),
            Arc::new(MockCategoryFilterRepository::new()),
            Arc::new(MockAttributeCatalog::new()),
        );

        let attribute_id = AttributeId::new();
        let result = use_case
            .execute(SetCategoryFiltersCommand {
                category_id: CategoryId::new(),
                attribute_ids: vec![attribute_id, attribute_id],
            })
            .await;

        assert!(matches!(
            result,
            Err(SetCategoryFiltersError::DuplicateAttributeIds)
        ));
    }

    #[tokio::test]
    async fn should_reject_unknown_attribute() {
        let category = category();
        let category_id = category.id();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_snapshots()
            .times(1)
            .returning(|_| Ok(HashMap::new()));

        let use_case = SetCategoryFilters::new(
            Arc::new(repository),
            Arc::new(MockCategoryFilterRepository::new()),
            Arc::new(catalog),
        );

        let result = use_case
            .execute(SetCategoryFiltersCommand {
                category_id,
                attribute_ids: vec![AttributeId::new()],
            })
            .await;

        assert!(matches!(
            result,
            Err(SetCategoryFiltersError::AttributeNotFound)
        ));
    }

    #[tokio::test]
    async fn should_reject_inactive_attribute() {
        let category = category();
        let category_id = category.id();
        let attribute_id = AttributeId::new();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_snapshots()
            .times(1)
            .returning(move |_| {
                Ok(HashMap::from([(
                    attribute_id,
                    AttributeCatalogSnapshot {
                        status: AttributeCatalogStatus::Draft,
                        data_type: "select".to_owned(),
                    },
                )]))
            });

        let use_case = SetCategoryFilters::new(
            Arc::new(repository),
            Arc::new(MockCategoryFilterRepository::new()),
            Arc::new(catalog),
        );

        let result = use_case
            .execute(SetCategoryFiltersCommand {
                category_id,
                attribute_ids: vec![attribute_id],
            })
            .await;

        assert!(matches!(
            result,
            Err(SetCategoryFiltersError::AttributeNotActive)
        ));
    }

    #[tokio::test]
    async fn should_reject_active_non_select_attribute() {
        let category = category();
        let category_id = category.id();
        let attribute_id = AttributeId::new();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let mut catalog = MockAttributeCatalog::new();
        catalog
            .expect_attribute_snapshots()
            .times(1)
            .returning(move |_| {
                Ok(HashMap::from([(
                    attribute_id,
                    AttributeCatalogSnapshot {
                        status: AttributeCatalogStatus::Active,
                        data_type: "text".to_owned(),
                    },
                )]))
            });

        let use_case = SetCategoryFilters::new(
            Arc::new(repository),
            Arc::new(MockCategoryFilterRepository::new()),
            Arc::new(catalog),
        );

        let result = use_case
            .execute(SetCategoryFiltersCommand {
                category_id,
                attribute_ids: vec![attribute_id],
            })
            .await;

        assert!(matches!(
            result,
            Err(SetCategoryFiltersError::UnsupportedAttributeType)
        ));
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_does_not_exist() {
        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = SetCategoryFilters::new(
            Arc::new(repository),
            Arc::new(MockCategoryFilterRepository::new()),
            Arc::new(MockAttributeCatalog::new()),
        );

        let result = use_case
            .execute(SetCategoryFiltersCommand {
                category_id: CategoryId::new(),
                attribute_ids: Vec::new(),
            })
            .await;

        assert!(matches!(
            result,
            Err(SetCategoryFiltersError::CategoryNotFound)
        ));
    }
}
