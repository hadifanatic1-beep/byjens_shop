use std::sync::Arc;

use crate::features::category::{
    application::{CategoryRepository, CategoryRepositoryError},
    domain::{CategoryId, CategorySort},
};

pub struct ReorderCategory {
    repository: Arc<dyn CategoryRepository>,
}

pub struct ReorderCategoryCommand {
    pub id: CategoryId,
    pub new_sort: i32,
}

impl ReorderCategory {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        reorder_command: ReorderCategoryCommand,
    ) -> Result<(), ReorderCategoryError> {
        let id = reorder_command.id;
        let new_sort = CategorySort::new(reorder_command.new_sort);

        self.repository
            .reorder_category(id, new_sort)
            .await
            .map_err(ReorderCategoryError::from)?;

        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ReorderCategoryError {
    #[error("category not found")]
    CategoryNotFound,

    #[error("Unexpected error during reorder category: {0}")]
    Unexpected(#[source] CategoryRepositoryError),
}

impl From<CategoryRepositoryError> for ReorderCategoryError {
    fn from(error: CategoryRepositoryError) -> Self {
        match error {
            CategoryRepositoryError::NotFound => Self::CategoryNotFound,
            other => Self::Unexpected(other),
        }
    }
}
