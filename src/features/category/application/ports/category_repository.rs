use async_trait::async_trait;
use thiserror::Error;

use crate::features::category::domain::{Category, CategoryId, CategorySlug, CategorySort};

#[derive(Debug, Error)]
pub enum CategoryRepositoryError {
    #[error("A category with the same unique field already exists")]
    Duplicate,

    #[error("Category not found")]
    NotFound,

    #[error("Category was modified concurrently")]
    Conflict,

    #[error("Parent category not found")]
    ParentNotFound,

    #[error("Category product type not found")]
    ProductTypeNotFound,

    #[error("The requested operation would create a circular category hierarchy")]
    CircularHierarchy,

    #[error("The existing category hierarchy is corrupted")]
    CorruptedHierarchy,

    #[error("Category has children and cannot be deleted")]
    HasChildren,

    #[error("Stored category data is invalid: {0}")]
    InvalidStoredData(String),

    #[error("Category storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait CategoryRepository: Send + Sync {
    async fn insert(&self, category: Category) -> Result<Category, CategoryRepositoryError>;

    async fn find_by_id(&self, id: CategoryId)
    -> Result<Option<Category>, CategoryRepositoryError>;

    async fn find_by_slug(
        &self,
        slug: &CategorySlug,
    ) -> Result<Option<Category>, CategoryRepositoryError>;

    /// Returns direct children of the specified parent.
    ///
    /// When `parent_id` is `None`, returns all root categories.
    async fn find_by_parent_id(
        &self,
        parent_id: Option<CategoryId>,
    ) -> Result<Vec<Category>, CategoryRepositoryError>;

    async fn update(&self, category: Category) -> Result<Category, CategoryRepositoryError>;

    async fn delete(&self, category_id: CategoryId) -> Result<(), CategoryRepositoryError>;

    async fn find_max_sort_by_parent(
        &self,
        parent_id: Option<CategoryId>,
    ) -> Result<Option<i32>, CategoryRepositoryError>;

    async fn reorder_category(
        &self,
        category_id: CategoryId,
        new_sort: CategorySort,
    ) -> Result<(), CategoryRepositoryError>;

    async fn normalize_siblings_sort(
        &self,
        parent_id: Option<CategoryId>,
    ) -> Result<(), CategoryRepositoryError>;

    async fn move_category_to_parent(
        &self,
        category_id: CategoryId,
        new_parent_id: Option<CategoryId>,
    ) -> Result<Category, CategoryRepositoryError>;

    /// Retrieves the specified category and its descendants when `root_id` is provided.
    ///
    /// When `root_id` is `None`, retrieves all categories in the hierarchy
    /// that are reachable from root categories.
    async fn find_tree_categories(
        &self,
        root_id: Option<CategoryId>,
    ) -> Result<Vec<Category>, CategoryRepositoryError>;
}
