use std::sync::Arc;

use thiserror::Error;

use crate::{
    features::category::{
        application::{
            CategoryFilterRepository, CategoryFilterRepositoryError, CategoryRepository,
            CategoryRepositoryError,
        },
        domain::CategoryId,
    },
    shared::kernel::AttributeId,
};

pub struct RemoveCategoryFilterCommand {
    pub category_id: CategoryId,
    pub attribute_id: AttributeId,
}

pub struct RemoveCategoryFilter {
    repository: Arc<dyn CategoryRepository>,
    filter_repository: Arc<dyn CategoryFilterRepository>,
}

impl RemoveCategoryFilter {
    pub fn new(
        repository: Arc<dyn CategoryRepository>,
        filter_repository: Arc<dyn CategoryFilterRepository>,
    ) -> Self {
        Self {
            repository,
            filter_repository,
        }
    }

    pub async fn execute(
        &self,
        command: RemoveCategoryFilterCommand,
    ) -> Result<(), RemoveCategoryFilterError> {
        self.repository
            .find_by_id(command.category_id)
            .await
            .map_err(RemoveCategoryFilterError::Unexpected)?
            .ok_or(RemoveCategoryFilterError::CategoryNotFound)?;

        self.filter_repository
            .remove_filter(command.category_id, command.attribute_id)
            .await
            .map_err(|error| match error {
                CategoryFilterRepositoryError::NotFound => {
                    RemoveCategoryFilterError::FilterNotFound
                }
                other => RemoveCategoryFilterError::FilterStorage(other),
            })?;

        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum RemoveCategoryFilterError {
    #[error("Category not found")]
    CategoryNotFound,

    #[error("Category filter was not found")]
    FilterNotFound,

    #[error("Unexpected error while loading category")]
    Unexpected(#[source] CategoryRepositoryError),

    #[error("Failed to store category filters")]
    FilterStorage(#[source] CategoryFilterRepositoryError),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::eq;

    use super::*;
    use crate::features::category::{
        application::{MockCategoryFilterRepository, MockCategoryRepository},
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

    #[tokio::test]
    async fn should_remove_existing_filter() {
        let category = category();
        let category_id = category.id();
        let attribute_id = AttributeId::new();

        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let mut filter_repository = MockCategoryFilterRepository::new();
        filter_repository
            .expect_remove_filter()
            .with(eq(category_id), eq(attribute_id))
            .times(1)
            .returning(|_, _| Ok(()));

        let use_case = RemoveCategoryFilter::new(Arc::new(repository), Arc::new(filter_repository));

        let result = use_case
            .execute(RemoveCategoryFilterCommand {
                category_id,
                attribute_id,
            })
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_filter_not_found_when_filter_does_not_exist() {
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
            .expect_remove_filter()
            .times(1)
            .returning(|_, _| Err(CategoryFilterRepositoryError::NotFound));

        let use_case = RemoveCategoryFilter::new(Arc::new(repository), Arc::new(filter_repository));

        let result = use_case
            .execute(RemoveCategoryFilterCommand {
                category_id,
                attribute_id: AttributeId::new(),
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveCategoryFilterError::FilterNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_does_not_exist() {
        let mut repository = MockCategoryRepository::new();
        repository
            .expect_find_by_id()
            .times(1)
            .returning(|_| Ok(None));

        let use_case = RemoveCategoryFilter::new(
            Arc::new(repository),
            Arc::new(MockCategoryFilterRepository::new()),
        );

        let result = use_case
            .execute(RemoveCategoryFilterCommand {
                category_id: CategoryId::new(),
                attribute_id: AttributeId::new(),
            })
            .await;

        assert!(matches!(
            result,
            Err(RemoveCategoryFilterError::CategoryNotFound)
        ));
    }
}
