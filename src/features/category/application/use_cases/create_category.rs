use std::sync::Arc;

use crate::features::category::{
    application::{
        CategoryRepository, CategoryRepositoryError, ProductTypeCatalog,
        ProductTypeCatalogError,
    },
    domain::{Category, CategoryError, CategoryId},
};
use crate::shared::kernel::ProductTypeId;

pub struct CreateCategory {
    repository: Arc<dyn CategoryRepository>,
    product_type_catalog: Arc<dyn ProductTypeCatalog>,
}

impl CreateCategory {
    pub fn new(
        repository: Arc<dyn CategoryRepository>,
        product_type_catalog: Arc<dyn ProductTypeCatalog>,
    ) -> Self {
        Self {
            repository,
            product_type_catalog,
        }
    }

    pub async fn execute(
        &self,
        input: CreateCategoryCommand,
    ) -> Result<Category, CreateCategoryError> {
        if let Some(product_type_id) = input.product_type_id {
            let exists = self
                .product_type_catalog
                .product_type_exists(product_type_id)
                .await
                .map_err(CreateCategoryError::UnexpectedProductTypeCatalog)?;

            if !exists {
                return Err(CreateCategoryError::ProductTypeNotFound);
            }
        }

        let new_category = Category::create(
            input.title_fa,
            input.title_en,
            input.slug,
            input.description,
            0,
            input.parent_id,
            input.product_type_id,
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
    pub product_type_id: Option<ProductTypeId>,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateCategoryError {
    #[error(transparent)]
    Domain(#[from] CategoryError),

    #[error("Category slug already exists")]
    DuplicateSlug,

    #[error("Parent category not found")]
    ParentNotFound,

    #[error("Category product type not found")]
    ProductTypeNotFound,

    #[error("Unexpected error while loading product type")]
    UnexpectedProductTypeCatalog(#[source] ProductTypeCatalogError),

    #[error("Unexpected error during category creation: {0}")]
    Unexpected(#[source] CategoryRepositoryError),
}

impl From<CategoryRepositoryError> for CreateCategoryError {
    fn from(error: CategoryRepositoryError) -> Self {
        match error {
            CategoryRepositoryError::Duplicate => Self::DuplicateSlug,
            CategoryRepositoryError::ParentNotFound => Self::ParentNotFound,
            CategoryRepositoryError::ProductTypeNotFound => Self::ProductTypeNotFound,
            other => Self::Unexpected(other),
        }
    }
}
