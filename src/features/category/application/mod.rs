pub mod builders;
pub mod ports;
pub mod read_models;
pub mod use_cases;

pub use ports::{
    AttributeCatalog, AttributeCatalogError, AttributeCatalogSnapshot, AttributeCatalogStatus,
    CategoryAttributeDetails, CategoryAttributeOptionDetails, CategoryFilterEntry,
    CategoryFilterRepository, CategoryFilterRepositoryError, CategoryRepository,
    CategoryRepositoryError, ProductTypeCatalog, ProductTypeCatalogError,
};
pub use read_models::CategoryTreeNode;
pub use use_cases::{
    create_category::{CreateCategory, CreateCategoryCommand, CreateCategoryError},
    delete_category::{DeleteCategory, DeleteCategoryError},
    get_category_attributes::{GetCategoryAttributes, GetCategoryAttributesError},
    get_category_by_id::{GetCategoryById, GetCategoryByIdError},
    get_category_by_slug::{GetCategoryBySlug, GetCategoryBySlugError},
    get_category_children::{GetCategoryChildren, GetCategoryChildrenError},
    get_category_subtree::{GetCategorySubtree, GetCategorySubtreeError},
    get_category_tree::{GetCategoryTree, GetCategoryTreeError},
    get_root_categories::{GetRootCategories, GetRootCategoriesError},
    move_category_to_parent::{
        MoveCategoryToParent, MoveCategoryToParentCommand, MoveCategoryToParentError,
    },
    remove_category_filter::{
        RemoveCategoryFilter, RemoveCategoryFilterCommand, RemoveCategoryFilterError,
    },
    reorder_category::{ReorderCategory, ReorderCategoryCommand, ReorderCategoryError},
    seed_category_filters_from_product_type::{
        SeedCategoryFiltersFromProductType, SeedCategoryFiltersFromProductTypeError,
    },
    set_category_filters::{
        SetCategoryFilters, SetCategoryFiltersCommand, SetCategoryFiltersError,
    },
    update_category_details::{
        UpdateCategoryDetails, UpdateCategoryDetailsCommand, UpdateCategoryDetailsError,
    },
};

#[cfg(test)]
pub use ports::{
    MockAttributeCatalog, MockCategoryFilterRepository, MockCategoryRepository,
    MockProductTypeCatalog,
};
