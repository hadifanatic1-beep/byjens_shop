use std::sync::Arc;

use crate::features::category::{
    application::{CategoryRepository, CategoryRepositoryError},
    domain::{Category, CategorySlug},
};

pub struct GetCategoryBySlug {
    repository: Arc<dyn CategoryRepository>,
}

impl GetCategoryBySlug {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        slug: CategorySlug,
    ) -> Result<Option<Category>, GetCategoryBySlugError> {
        self.repository
            .find_by_slug(&slug)
            .await
            .map_err(GetCategoryBySlugError::Unexpected)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum GetCategoryBySlugError {
    #[error("Unexpected error while retrieving category")]
    Unexpected(#[source] CategoryRepositoryError),
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::features::category::{
        application::MockCategoryRepository,
        domain::{Category, CategorySlug},
    };

    use mockall::predicate::*;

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
    async fn should_return_category_when_slug_exists() {
        let category = create_category();
        let expected = category.clone();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_slug()
            .with(eq(CategorySlug::new("electronics").unwrap()))
            .times(1)
            .returning(move |_| Ok(Some(category.clone())));

        let use_case = GetCategoryBySlug::new(Arc::new(repository));

        let result = use_case
            .execute(CategorySlug::new("electronics").unwrap())
            .await;

        assert_eq!(result.unwrap().unwrap(), expected);
    }

    #[tokio::test]
    async fn should_return_none_when_category_does_not_exist() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_slug()
            .with(eq(CategorySlug::new("unknown-category").unwrap()))
            .times(1)
            .returning(|_| Ok(None));

        let use_case = GetCategoryBySlug::new(Arc::new(repository));

        let result = use_case
            .execute(CategorySlug::new("unknown-category").unwrap())
            .await;

        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_storage_error() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_slug()
            .with(eq(CategorySlug::new("electronics").unwrap()))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = GetCategoryBySlug::new(Arc::new(repository));

        let result = use_case
            .execute(CategorySlug::new("electronics").unwrap())
            .await;

        assert!(matches!(
            result,
            Err(GetCategoryBySlugError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_stored_data_is_invalid() {
        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_slug()
            .with(eq(CategorySlug::new("electronics").unwrap()))
            .times(1)
            .returning(|_slug| {
                Err(CategoryRepositoryError::InvalidStoredData(
                    "corrupted category row".to_string(),
                ))
            });

        let use_case = GetCategoryBySlug::new(Arc::new(repository));

        let result = use_case
            .execute(CategorySlug::new("electronics").unwrap())
            .await;

        assert!(matches!(
            result,
            Err(GetCategoryBySlugError::Unexpected(
                CategoryRepositoryError::InvalidStoredData(message)
            )) if message == "corrupted category row"
        ));
    }
}
