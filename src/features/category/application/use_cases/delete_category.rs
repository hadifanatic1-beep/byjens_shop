use std::sync::Arc;

use thiserror::Error;

use crate::features::category::{
    application::{CategoryRepository, CategoryRepositoryError},
    domain::CategoryId,
};

pub struct DeleteCategory {
    repository: Arc<dyn CategoryRepository>,
}

impl DeleteCategory {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(&self, category_id: CategoryId) -> Result<(), DeleteCategoryError> {
        self.repository
            .delete(category_id)
            .await
            .map_err(DeleteCategoryError::from)
    }
}

#[derive(Debug, Error)]
pub enum DeleteCategoryError {
    #[error("Category not found")]
    CategoryNotFound,

    #[error("Cannot delete a category that has children")]
    CategoryHasChildren,

    #[error("Unexpected error during category deletion")]
    Unexpected(#[source] CategoryRepositoryError),
}

impl From<CategoryRepositoryError> for DeleteCategoryError {
    fn from(error: CategoryRepositoryError) -> Self {
        match error {
            CategoryRepositoryError::NotFound => Self::CategoryNotFound,
            CategoryRepositoryError::HasChildren => Self::CategoryHasChildren,
            other => Self::Unexpected(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use mockall::predicate::*;

    use super::*;
    use crate::features::category::application::{CategoryRepositoryError, MockCategoryRepository};

    #[tokio::test]
    async fn should_delete_category_successfully() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_delete()
            .with(eq(category_id))
            .times(1)
            .returning(|_| Ok(()));

        let use_case = DeleteCategory::new(Arc::new(repository));

        let result = use_case.execute(category_id).await;

        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_does_not_exist() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_delete()
            .with(eq(category_id))
            .times(1)
            .returning(|_| Err(CategoryRepositoryError::NotFound));

        let use_case = DeleteCategory::new(Arc::new(repository));

        let result = use_case.execute(category_id).await;

        assert!(matches!(result, Err(DeleteCategoryError::CategoryNotFound)));
    }

    #[tokio::test]
    async fn should_return_category_has_children_when_category_has_children() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_delete()
            .with(eq(category_id))
            .times(1)
            .returning(|_| Err(CategoryRepositoryError::HasChildren));

        let use_case = DeleteCategory::new(Arc::new(repository));

        let result = use_case.execute(category_id).await;

        assert!(matches!(
            result,
            Err(DeleteCategoryError::CategoryHasChildren)
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_storage_error() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_delete()
            .with(eq(category_id))
            .times(1)
            .returning(|_id| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = DeleteCategory::new(Arc::new(repository));

        let result = use_case.execute(category_id).await;

        assert!(matches!(
            result,
            Err(DeleteCategoryError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }
}
