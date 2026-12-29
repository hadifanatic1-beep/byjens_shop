use crate::{
    features::category::application::{
        CreateCategoryError, DeleteCategoryError, GetCategoryAttributesError, GetCategoryByIdError,
        GetCategoryBySlugError, GetCategoryChildrenError, GetCategorySubtreeError,
        GetCategoryTreeError, GetRootCategoriesError, MoveCategoryToParentError,
        RemoveCategoryFilterError, ReorderCategoryError, SeedCategoryFiltersFromProductTypeError,
        SetCategoryFiltersError, UpdateCategoryDetailsError,
    },
    shared::http::error::ApiError,
};

use crate::features::category::application::{
    AttributeCatalogError, CategoryFilterRepositoryError, ProductTypeCatalogError,
};

fn map_product_type_error(error: ProductTypeCatalogError) -> ApiError {
    match error {
        ProductTypeCatalogError::Storage(message) => {
            ApiError::internal_server_error().with_internal_detail(message)
        }
        ProductTypeCatalogError::InvalidResponse => ApiError::internal_server_error(),
    }
}

fn map_attribute_catalog_error(error: AttributeCatalogError) -> ApiError {
    match error {
        AttributeCatalogError::Storage(message) => {
            ApiError::internal_server_error().with_internal_detail(message)
        }
        AttributeCatalogError::InvalidResponse => ApiError::internal_server_error(),
    }
}

impl From<CreateCategoryError> for ApiError {
    fn from(error: CreateCategoryError) -> Self {
        match error {
            CreateCategoryError::ParentNotFound => Self::not_found(
                "CATEGORY_PARENT_NOT_FOUND",
                "The parent category was not found",
            ),

            CreateCategoryError::ProductTypeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_NOT_FOUND",
                "Category product type was not found",
            ),

            CreateCategoryError::UnexpectedProductTypeCatalog(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }

            CreateCategoryError::DuplicateSlug => Self::conflict(
                "CATEGORY_SLUG_ALREADY_EXISTS",
                "A category with this slug already exists",
            ),

            CreateCategoryError::Domain(source) => {
                Self::unprocessable_entity("CATEGORY_INVALID", source.to_string())
            }

            CreateCategoryError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<DeleteCategoryError> for ApiError {
    fn from(error: DeleteCategoryError) -> Self {
        match error {
            DeleteCategoryError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "Category not found")
            }

            DeleteCategoryError::CategoryHasChildren => Self::conflict(
                "CATEGORY_HAS_CHILDREN",
                "Category cannot be deleted because it has children",
            ),

            DeleteCategoryError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryByIdError> for ApiError {
    fn from(error: GetCategoryByIdError) -> Self {
        match error {
            GetCategoryByIdError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryBySlugError> for ApiError {
    fn from(error: GetCategoryBySlugError) -> Self {
        match error {
            GetCategoryBySlugError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryChildrenError> for ApiError {
    fn from(error: GetCategoryChildrenError) -> Self {
        match error {
            GetCategoryChildrenError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategorySubtreeError> for ApiError {
    fn from(error: GetCategorySubtreeError) -> Self {
        match error {
            GetCategorySubtreeError::RootCategoryNotFound(_) => {
                Self::not_found("CATEGORY_NOT_FOUND", "Root category not found")
            }

            GetCategorySubtreeError::TreeBuilder(error) => {
                ApiError::internal_server_error().with_internal_detail(error.to_string())
            }

            GetCategorySubtreeError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryTreeError> for ApiError {
    fn from(error: GetCategoryTreeError) -> Self {
        match error {
            GetCategoryTreeError::CategoryTreeBuilder(error) => {
                ApiError::internal_server_error().with_internal_detail(error.to_string())
            }

            GetCategoryTreeError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetRootCategoriesError> for ApiError {
    fn from(error: GetRootCategoriesError) -> Self {
        match error {
            GetRootCategoriesError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<MoveCategoryToParentError> for ApiError {
    fn from(error: MoveCategoryToParentError) -> Self {
        match error {
            MoveCategoryToParentError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "Category not found")
            }

            MoveCategoryToParentError::ParentNotFound => {
                Self::not_found("CATEGORY_PARENT_NOT_FOUND", "Parent category not found")
            }

            MoveCategoryToParentError::CircularHierarchy => Self::conflict(
                "CATEGORY_CIRCULAR_HIERARCHY",
                "Moving this category would create a circular hierarchy",
            ),

            MoveCategoryToParentError::CorruptedHierarchy => ApiError::internal_server_error()
                .with_internal_detail("Category hierarchy is corrupted"),

            MoveCategoryToParentError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<ReorderCategoryError> for ApiError {
    fn from(error: ReorderCategoryError) -> Self {
        match error {
            ReorderCategoryError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "Category not found")
            }

            ReorderCategoryError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<UpdateCategoryDetailsError> for ApiError {
    fn from(error: UpdateCategoryDetailsError) -> Self {
        match error {
            UpdateCategoryDetailsError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "Category not found")
            }

            UpdateCategoryDetailsError::DuplicateSlug => Self::conflict(
                "CATEGORY_SLUG_ALREADY_EXISTS",
                "Category slug already exists",
            ),

            UpdateCategoryDetailsError::ProductTypeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_NOT_FOUND",
                "Category product type was not found",
            ),

            UpdateCategoryDetailsError::UnexpectedProductTypeCatalog(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }

            UpdateCategoryDetailsError::ConcurrentModification => Self::conflict(
                "CATEGORY_CONCURRENTLY_MODIFIED",
                "Category was modified concurrently, please retry",
            ),

            UpdateCategoryDetailsError::Domain(source) => {
                Self::unprocessable_entity("CATEGORY_VALIDATION_ERROR", source.to_string())
            }

            UpdateCategoryDetailsError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryAttributesError> for ApiError {
    fn from(error: GetCategoryAttributesError) -> Self {
        match error {
            GetCategoryAttributesError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "The category was not found")
            }

            GetCategoryAttributesError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }

            GetCategoryAttributesError::FilterStorage(source) => match source {
                CategoryFilterRepositoryError::NotFound => {
                    Self::not_found("CATEGORY_NOT_FOUND", "The category was not found")
                }
                other => ApiError::internal_server_error().with_internal_detail(other.to_string()),
            },

            GetCategoryAttributesError::AttributeCatalogUnavailable(source) => {
                map_attribute_catalog_error(source)
            }
        }
    }
}

impl From<SetCategoryFiltersError> for ApiError {
    fn from(error: SetCategoryFiltersError) -> Self {
        match error {
            SetCategoryFiltersError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "The category was not found")
            }

            SetCategoryFiltersError::DuplicateAttributeIds => Self::unprocessable_entity(
                "CATEGORY_FILTER_DUPLICATE_ATTRIBUTE",
                "Each attribute can appear only once in a category filter configuration",
            ),

            SetCategoryFiltersError::AttributeNotFound => Self::not_found(
                "ATTRIBUTE_NOT_FOUND",
                "An attribute was not found in the attribute catalog",
            ),

            SetCategoryFiltersError::AttributeNotActive => Self::unprocessable_entity(
                "CATEGORY_FILTER_ATTRIBUTE_NOT_ACTIVE",
                "All filter attributes must be active",
            ),

            SetCategoryFiltersError::UnsupportedAttributeType => Self::unprocessable_entity(
                "CATEGORY_FILTER_ATTRIBUTE_TYPE_NOT_SUPPORTED",
                "Only select attributes can be configured as category filters",
            ),

            SetCategoryFiltersError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }

            SetCategoryFiltersError::FilterStorage(source) => match source {
                CategoryFilterRepositoryError::NotFound => {
                    Self::not_found("CATEGORY_NOT_FOUND", "The category was not found")
                }
                other => ApiError::internal_server_error().with_internal_detail(other.to_string()),
            },

            SetCategoryFiltersError::AttributeCatalogUnavailable(source) => {
                map_attribute_catalog_error(source)
            }
        }
    }
}

impl From<RemoveCategoryFilterError> for ApiError {
    fn from(error: RemoveCategoryFilterError) -> Self {
        match error {
            RemoveCategoryFilterError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "The category was not found")
            }

            RemoveCategoryFilterError::FilterNotFound => Self::not_found(
                "CATEGORY_FILTER_NOT_FOUND",
                "The category filter was not found",
            ),

            RemoveCategoryFilterError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }

            RemoveCategoryFilterError::FilterStorage(source) => match source {
                CategoryFilterRepositoryError::NotFound => {
                    Self::not_found("CATEGORY_NOT_FOUND", "The category was not found")
                }
                other => ApiError::internal_server_error().with_internal_detail(other.to_string()),
            },
        }
    }
}

impl From<SeedCategoryFiltersFromProductTypeError> for ApiError {
    fn from(error: SeedCategoryFiltersFromProductTypeError) -> Self {
        match error {
            SeedCategoryFiltersFromProductTypeError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "The category was not found")
            }

            SeedCategoryFiltersFromProductTypeError::ProductTypeNotSet => {
                Self::unprocessable_entity(
                    "CATEGORY_PRODUCT_TYPE_NOT_SET",
                    "Category has no product type to seed filters from",
                )
            }

            SeedCategoryFiltersFromProductTypeError::Unexpected(source) => {
                ApiError::internal_server_error().with_internal_detail(source.to_string())
            }

            SeedCategoryFiltersFromProductTypeError::FilterStorage(source) => match source {
                CategoryFilterRepositoryError::NotFound => {
                    Self::not_found("CATEGORY_NOT_FOUND", "The category was not found")
                }
                other => ApiError::internal_server_error().with_internal_detail(other.to_string()),
            },

            SeedCategoryFiltersFromProductTypeError::CatalogUnavailable(source) => {
                map_product_type_error(source)
            }

            SeedCategoryFiltersFromProductTypeError::AttributeCatalogUnavailable(source) => {
                map_attribute_catalog_error(source)
            }

            SeedCategoryFiltersFromProductTypeError::AttributeNotFound => Self::not_found(
                "ATTRIBUTE_NOT_FOUND",
                "A linked attribute was not found",
            ),

            SeedCategoryFiltersFromProductTypeError::AttributeNotActive => {
                Self::unprocessable_entity(
                    "CATEGORY_FILTER_ATTRIBUTE_NOT_ACTIVE",
                    "All filter attributes must be active",
                )
            }

            SeedCategoryFiltersFromProductTypeError::UnsupportedAttributeType => {
                Self::unprocessable_entity(
                    "CATEGORY_FILTER_ATTRIBUTE_TYPE_NOT_SUPPORTED",
                    "Only select attributes can be configured as category filters",
                )
            }
        }
    }
}
