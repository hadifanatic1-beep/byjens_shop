use std::sync::Arc;

use thiserror::Error;

use crate::features::category::{
    application::{CategoryRepository, CategoryRepositoryError},
    domain::{Category, CategoryId},
};

pub struct MoveCategoryToParent {
    repository: Arc<dyn CategoryRepository>,
}

pub struct MoveCategoryToParentCommand {
    pub category_id: CategoryId,
    pub new_parent_id: Option<CategoryId>,
}

impl MoveCategoryToParent {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: MoveCategoryToParentCommand,
    ) -> Result<Category, MoveCategoryToParentError> {
        self.repository
            .move_category_to_parent(command.category_id, command.new_parent_id)
            .await
            .map_err(|error| match error {
                CategoryRepositoryError::NotFound => MoveCategoryToParentError::CategoryNotFound,
                CategoryRepositoryError::ParentNotFound => {
                    MoveCategoryToParentError::ParentNotFound
                }
                CategoryRepositoryError::CircularHierarchy => {
                    MoveCategoryToParentError::CircularHierarchy
                }
                CategoryRepositoryError::CorruptedHierarchy => {
                    MoveCategoryToParentError::CorruptedHierarchy
                }
                other => MoveCategoryToParentError::Unexpected(other),
            })
    }
}

#[derive(Debug, Error)]
pub enum MoveCategoryToParentError {
    #[error("Category not found")]
    CategoryNotFound,

    #[error("Parent category not found")]
    ParentNotFound,

    #[error("The requested move would create a circular hierarchy")]
    CircularHierarchy,

    #[error("The existing category hierarchy is corrupted")]
    CorruptedHierarchy,

    #[error("Unexpected error while moving category")]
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
    async fn should_move_category_to_new_parent() {
        let category_id = CategoryId::new();
        let new_parent_id = CategoryId::new();

        let moved_category = create_category(Some(new_parent_id));
        let expected_category = moved_category.clone();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_move_category_to_parent()
            .with(eq(category_id), eq(Some(new_parent_id)))
            .times(1)
            .returning(move |_, _| Ok(moved_category.clone()));

        let use_case = MoveCategoryToParent::new(Arc::new(repository));

        let result = use_case
            .execute(MoveCategoryToParentCommand {
                category_id,
                new_parent_id: Some(new_parent_id),
            })
            .await
            .unwrap();

        assert_eq!(result, expected_category);
        assert_eq!(result.parent_id(), Some(new_parent_id));
    }

    #[tokio::test]
    async fn should_move_category_to_root() {
        let category_id = CategoryId::new();

        let moved_category = create_category(None);
        let expected_category = moved_category.clone();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_move_category_to_parent()
            .with(eq(category_id), eq(None))
            .times(1)
            .returning(move |_, _| Ok(moved_category.clone()));

        let use_case = MoveCategoryToParent::new(Arc::new(repository));

        let result = use_case
            .execute(MoveCategoryToParentCommand {
                category_id,
                new_parent_id: None,
            })
            .await
            .unwrap();

        assert_eq!(result, expected_category);
        assert_eq!(result.parent_id(), None);
    }

    #[tokio::test]
    async fn should_return_category_not_found_when_category_does_not_exist() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_move_category_to_parent()
            .with(eq(category_id), eq(None))
            .times(1)
            .returning(|_, _| Err(CategoryRepositoryError::NotFound));

        let use_case = MoveCategoryToParent::new(Arc::new(repository));

        let result = use_case
            .execute(MoveCategoryToParentCommand {
                category_id,
                new_parent_id: None,
            })
            .await;

        assert!(matches!(
            result,
            Err(MoveCategoryToParentError::CategoryNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_parent_not_found_when_new_parent_does_not_exist() {
        let category_id = CategoryId::new();
        let parent_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_move_category_to_parent()
            .with(eq(category_id), eq(Some(parent_id)))
            .times(1)
            .returning(|_, _| Err(CategoryRepositoryError::ParentNotFound));

        let use_case = MoveCategoryToParent::new(Arc::new(repository));

        let result = use_case
            .execute(MoveCategoryToParentCommand {
                category_id,
                new_parent_id: Some(parent_id),
            })
            .await;

        assert!(matches!(
            result,
            Err(MoveCategoryToParentError::ParentNotFound)
        ));
    }

    #[tokio::test]
    async fn should_return_circular_hierarchy_when_move_creates_cycle() {
        let category_id = CategoryId::new();
        let parent_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_move_category_to_parent()
            .with(eq(category_id), eq(Some(parent_id)))
            .times(1)
            .returning(|_, _| Err(CategoryRepositoryError::CircularHierarchy));

        let use_case = MoveCategoryToParent::new(Arc::new(repository));

        let result = use_case
            .execute(MoveCategoryToParentCommand {
                category_id,
                new_parent_id: Some(parent_id),
            })
            .await;

        assert!(matches!(
            result,
            Err(MoveCategoryToParentError::CircularHierarchy)
        ));
    }

    #[tokio::test]
    async fn should_return_corrupted_hierarchy_when_hierarchy_has_cycle() {
        let category_id = CategoryId::new();
        let parent_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_move_category_to_parent()
            .with(eq(category_id), eq(Some(parent_id)))
            .times(1)
            .returning(|_, _| Err(CategoryRepositoryError::CorruptedHierarchy));

        let use_case = MoveCategoryToParent::new(Arc::new(repository));

        let result = use_case
            .execute(MoveCategoryToParentCommand {
                category_id,
                new_parent_id: Some(parent_id),
            })
            .await;

        assert!(matches!(
            result,
            Err(MoveCategoryToParentError::CorruptedHierarchy)
        ));
    }

    #[tokio::test]
    async fn should_return_unexpected_when_repository_returns_storage_error() {
        let category_id = CategoryId::new();

        let mut repository = MockCategoryRepository::new();

        repository
            .expect_move_category_to_parent()
            .with(eq(category_id), eq(None))
            .times(1)
            .returning(|_, _| {
                Err(CategoryRepositoryError::Storage(Box::new(
                    std::io::Error::other("database error"),
                )))
            });

        let use_case = MoveCategoryToParent::new(Arc::new(repository));

        let result = use_case
            .execute(MoveCategoryToParentCommand {
                category_id,
                new_parent_id: None,
            })
            .await;

        assert!(matches!(
            result,
            Err(MoveCategoryToParentError::Unexpected(
                CategoryRepositoryError::Storage(_)
            ))
        ));
    }
}
