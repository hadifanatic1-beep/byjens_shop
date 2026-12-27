use std::sync::Arc;

use thiserror::Error;

use crate::features::category::{
    application::{CategoryRepository, CategoryRepositoryError},
    domain::{Category, CategoryId},
};

pub struct GetCategoryById {
    repo: Arc<dyn CategoryRepository>,
}

impl GetCategoryById {
    pub fn new(repo: Arc<dyn CategoryRepository>) -> Self {
        Self { repo }
    }

    pub async fn execute(&self, id: CategoryId) -> Result<Option<Category>, GetCategoryByIdError> {
        self.repo
            .find_by_id(id)
            .await
            .map_err(GetCategoryByIdError::Unexpected)
    }
}

#[derive(Debug, Error)]
pub enum GetCategoryByIdError {
    #[error("Unexpected error while retrieving category")]
    Unexpected(#[source] CategoryRepositoryError),
}

#[cfg(test)]
mod tests {
    use super::*;

    use mockall::predicate::*;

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
    async fn should_return_category_when_category_exists() {
        let category = create_category();
        let category_id = category.id();

        let expected_category = category.clone();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let use_case = GetCategoryById::new(Arc::new(repository));

        let result = use_case.execute(category_id).await;

        let returned = result.unwrap().expect("expected category to exist");

        assert_eq!(returned, expected_category);
    }

    #[tokio::test]
    async fn should_return_none_when_category_does_not_exist() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(|_| Ok(None));

        let use_case = GetCategoryById::new(Arc::new(repository));

        let result = use_case.execute(category_id).await;

        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_storage_error() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = GetCategoryById::new(Arc::new(repository));

        let result = use_case.execute(category_id).await;

        assert!(matches!(
            result,
            Err(GetCategoryByIdError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_invalid_stored_data() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_id()
            .with(eq(category_id))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::InvalidStoredData(
                    "invalid stored slug".to_string(),
                ))
            });

        let use_case = GetCategoryById::new(Arc::new(repository));

        let result = use_case.execute(category_id).await;

        assert!(matches!(
            result,
            Err(GetCategoryByIdError::Unexpected(
                CategoryRepositoryError::InvalidStoredData(_)
            ))
        ));
    }
}
