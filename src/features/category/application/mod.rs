pub mod builders;
pub mod models;
pub mod ports;
pub mod use_cases;

pub use models::CategoryTreeNode;
pub use ports::{CategoryRepository, CategoryRepositoryError};
pub use use_cases::create_category::{CreateCategory, CreateCategoryCommand, CreateCategoryError};
pub use use_cases::delete_category::{DeleteCategory, DeleteCategoryError};
pub use use_cases::get_category_by_id::{GetCategoryById, GetCategoryByIdError};
pub use use_cases::get_category_by_slug::{GetCategoryBySlug, GetCategoryBySlugError};
pub use use_cases::get_category_children::{GetCategoryChildren, GetCategoryChildrenError};
pub use use_cases::get_category_subtree::{GetCategorySubtree, GetCategorySubtreeError};
pub use use_cases::get_category_tree::{GetCategoryTree, GetCategoryTreeError};
pub use use_cases::get_root_categories::{GetRootCategories, GetRootCategoriesError};
pub use use_cases::move_category_to_parent::{
    MoveCategoryToParent, MoveCategoryToParentCommand, MoveCategoryToParentError,
};
pub use use_cases::reorder_category::{
    ReorderCategory, ReorderCategoryCommand, ReorderCategoryError,
};
pub use use_cases::update_category_details::{
    UpdateCategoryDetails, UpdateCategoryDetailsCommand, UpdateCategoryDetailsError,
};

#[cfg(test)]
pub use ports::MockCategoryRepository;
