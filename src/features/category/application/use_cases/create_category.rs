use std::sync::Arc;

use crate::features::category::{
    application::{CategoryRepository, CategoryRepositoryError},
    domain::{Category, CategoryError, CategoryId},
};

pub struct CreateCategory {
    repository: Arc<dyn CategoryRepository>,
}

impl CreateCategory {
    pub fn new(repository: Arc<dyn CategoryRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        input: CreateCategoryCommand,
    ) -> Result<Category, CreateCategoryError> {
        let new_category = Category::create(
            input.title_fa,
            input.title_en,
            input.slug,
            input.description,
            0,
            input.parent_id,
        )?;

        let created = self
            .repository
            .insert(new_category)
            .await
            .map_err(CreateCategoryError::from)?;

        Ok(created)
    }
}

pub struct CreateCategoryCommand {
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub parent_id: Option<CategoryId>,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateCategoryError {
    #[error(transparent)]
    Domain(#[from] CategoryError),

    #[error("Category slug already exists")]
    DuplicateSlug,

    #[error("Parent category not found")]
    ParentNotFound,

    #[error("Unexpected error during category creation: {0}")]
    Unexpected(#[source] CategoryRepositoryError),
}

impl From<CategoryRepositoryError> for CreateCategoryError {
    fn from(error: CategoryRepositoryError) -> Self {
        match error {
            CategoryRepositoryError::Duplicate => Self::DuplicateSlug,
            CategoryRepositoryError::ParentNotFound => Self::ParentNotFound,
            other => Self::Unexpected(other),
        }
    }
}
