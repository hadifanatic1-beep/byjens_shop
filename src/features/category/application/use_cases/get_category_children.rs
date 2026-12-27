use std::sync::Arc;

use thiserror::Error;

use crate::features::category::{
    application::{CategoryRepository, CategoryRepositoryError},
    domain::{Category, CategoryId},
};

pub struct GetCategoryChildren {
    repository: Arc<dyn CategoryRepository>,
}

impl GetCategoryChildren {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        parent_id: CategoryId,
    ) -> Result<Vec<Category>, GetCategoryChildrenError> {
        self.repository
            .find_by_parent_id(Some(parent_id))
            .await
            .map_err(GetCategoryChildrenError::Unexpected)
    }
}

#[derive(Debug, Error)]
pub enum GetCategoryChildrenError {
    #[error("Unexpected error while retrieving category children")]
    Unexpected(#[source] CategoryRepositoryError),
}

#[cfg(test)]
mod tests {
    use mockall::predicate::*;

    use super::*;
    use crate::features::category::{application::MockCategoryRepository, domain::Category};

    fn create_category(parent_id: Option<CategoryId>) -> Category {
        Category::create(
            "الکترونیک",
            "Electronics",
            "electronics",
            None,
            1,
            parent_id,
            None,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn should_return_children_when_parent_has_children() {
        let parent_id = CategoryId::new();
        let expected = vec![create_category(Some(parent_id))];
        let children = expected.clone();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_parent_id()
            .with(eq(Some(parent_id)))
            .times(1)
            .returning(move |_| Ok(children.clone()));

        let use_case = GetCategoryChildren::new(Arc::new(repository));

        let result = use_case.execute(parent_id).await;

        assert_eq!(result.unwrap(), expected);
    }

    #[tokio::test]
    async fn should_return_empty_vec_when_parent_has_no_children() {
        let parent_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_parent_id()
            .with(eq(Some(parent_id)))
            .times(1)
            .returning(|_| Ok(vec![]));

        let use_case = GetCategoryChildren::new(Arc::new(repository));

        let result = use_case.execute(parent_id).await;

        assert!(result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_storage_error() {
        let parent_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_parent_id()
            .with(eq(Some(parent_id)))
            .times(1)
            .returning(|_| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = GetCategoryChildren::new(Arc::new(repository));

        let result = use_case.execute(parent_id).await;

        assert!(matches!(
            result,
            Err(GetCategoryChildrenError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_stored_data_is_invalid() {
        let parent_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_find_by_parent_id()
            .with(eq(Some(parent_id)))
            .times(1)
            .returning(|_parent_id| {
                Err(CategoryRepositoryError::InvalidStoredData(
                    "corrupted category row".to_string(),
                ))
            });

        let use_case = GetCategoryChildren::new(Arc::new(repository));

        let result = use_case.execute(parent_id).await;

        assert!(matches!(
            result,
            Err(GetCategoryChildrenError::Unexpected(
                CategoryRepositoryError::InvalidStoredData(_)
            ))
        ));
    }
}
