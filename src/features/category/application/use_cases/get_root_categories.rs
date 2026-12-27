use std::sync::Arc;

use thiserror::Error;

use crate::features::category::{
    application::{CategoryRepository, CategoryRepositoryError},
    domain::Category,
};

pub struct GetRootCategories {
    repository: Arc<dyn CategoryRepository>,
}

impl GetRootCategories {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(&self) -> Result<Vec<Category>, GetRootCategoriesError> {
        self.repository
            .find_by_parent_id(None)
            .await
            .map_err(GetRootCategoriesError::Unexpected)
    }
}

#[derive(Debug, Error)]
pub enum GetRootCategoriesError {
    #[error("Unexpected error while retrieving root categories")]
    Unexpected(#[source] CategoryRepositoryError),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::*;

    use super::*;
    use crate::features::category::{application::MockCategoryRepository, domain::Category};

    fn create_category() -> Category {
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
    async fn should_return_root_categories() {
        let expected = vec![create_category()];
        let categories = expected.clone();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_parent_id()
            .with(eq(None))
            .times(1)
            .returning(move |_| Ok(categories.clone()));

        let use_case = GetRootCategories::new(Arc::new(repository));

        let result = use_case.execute().await;

        assert_eq!(result.unwrap(), expected);
    }

    #[tokio::test]
    async fn should_return_empty_vec_when_no_root_categories_exist() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_parent_id()
            .with(eq(None))
            .times(1)
            .returning(|_| Ok(vec![]));

        let use_case = GetRootCategories::new(Arc::new(repository));

        let result = use_case.execute().await;

        assert!(result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_storage_error() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_parent_id()
            .with(eq(None))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = GetRootCategories::new(Arc::new(repository));

        let result = use_case.execute().await;

        assert!(matches!(
            result,
            Err(GetRootCategoriesError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_stored_data_is_invalid() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_parent_id()
            .with(eq(None))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::InvalidStoredData(
                    "corrupted root category row".to_string(),
                ))
            });

        let use_case = GetRootCategories::new(Arc::new(repository));

        let result = use_case.execute().await;

        assert!(matches!(
            result,
            Err(GetRootCategoriesError::Unexpected(
                CategoryRepositoryError::InvalidStoredData(_)
            ))
        ));
    }
}
