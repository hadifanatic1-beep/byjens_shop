pub mod builders;
pub mod ports;
pub mod read_models;
pub mod use_cases;

pub use ports::{
    CategoryAttributeDetails, CategoryAttributeOptionDetails, CategoryRepository,
    CategoryRepositoryError, ProductTypeCatalog, ProductTypeCatalogError,
};
pub use read_models::CategoryTreeNode;
pub use use_cases::{
    create_category::{CreateCategory, CreateCategoryCommand, CreateCategoryError},
    delete_category::{DeleteCategory, DeleteCategoryError},
    get_category_attributes::{
        GetCategoryAttributes, GetCategoryAttributesError,
    },
    get_category_by_id::{GetCategoryById, GetCategoryByIdError},
    get_category_by_slug::{GetCategoryBySlug, GetCategoryBySlugError},
    get_category_children::{GetCategoryChildren, GetCategoryChildrenError},
    get_category_subtree::{GetCategorySubtree, GetCategorySubtreeError},
    get_category_tree::{GetCategoryTree, GetCategoryTreeError},
    get_root_categories::{GetRootCategories, GetRootCategoriesError},
    move_category_to_parent::{
        MoveCategoryToParent, MoveCategoryToParentCommand, MoveCategoryToParentError,
    },
    reorder_category::{ReorderCategory, ReorderCategoryCommand, ReorderCategoryError},
    update_category_details::{
        UpdateCategoryDetails, UpdateCategoryDetailsCommand, UpdateCategoryDetailsError,
    },
};

#[cfg(test)]
pub use ports::{MockCategoryRepository, MockProductTypeCatalog};
