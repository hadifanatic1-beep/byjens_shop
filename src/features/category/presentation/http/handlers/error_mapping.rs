use crate::{
    features::category::application::{
        CreateCategoryError, DeleteCategoryError, GetCategoryAttributesError,
        GetCategoryByIdError, GetCategoryBySlugError,
        GetCategoryChildrenError, GetCategorySubtreeError, GetCategoryTreeError,
        GetRootCategoriesError, MoveCategoryToParentError, ReorderCategoryError,
        UpdateCategoryDetailsError,
    },
    shared::http::error::ApiError,
};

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
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            CreateCategoryError::DuplicateSlug => Self::conflict(
                "CATEGORY_SLUG_ALREADY_EXISTS",
                "A category with this slug already exists",
            ),

            CreateCategoryError::Domain(source) => {
                Self::unprocessable_entity("CATEGORY_INVALID", source.to_string())
            }

            CreateCategoryError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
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
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryAttributesError> for ApiError {
    fn from(error: GetCategoryAttributesError) -> Self {
        match error {
            GetCategoryAttributesError::CategoryNotFound => {
                Self::not_found("CATEGORY_NOT_FOUND", "Category not found")
            }

            GetCategoryAttributesError::CatalogUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            GetCategoryAttributesError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryByIdError> for ApiError {
    fn from(error: GetCategoryByIdError) -> Self {
        match error {
            GetCategoryByIdError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryBySlugError> for ApiError {
    fn from(error: GetCategoryBySlugError) -> Self {
        match error {
            GetCategoryBySlugError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryChildrenError> for ApiError {
    fn from(error: GetCategoryChildrenError) -> Self {
        match error {
            GetCategoryChildrenError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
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
                Self::internal_server_error().with_internal_detail(error.to_string())
            }

            GetCategorySubtreeError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetCategoryTreeError> for ApiError {
    fn from(error: GetCategoryTreeError) -> Self {
        match error {
            GetCategoryTreeError::CategoryTreeBuilder(error) => {
                Self::internal_server_error().with_internal_detail(error.to_string())
            }

            GetCategoryTreeError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetRootCategoriesError> for ApiError {
    fn from(error: GetRootCategoriesError) -> Self {
        match error {
            GetRootCategoriesError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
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

            MoveCategoryToParentError::CorruptedHierarchy => Self::internal_server_error()
                .with_internal_detail("Category hierarchy is corrupted"),

            MoveCategoryToParentError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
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
                Self::internal_server_error().with_internal_detail(source.to_string())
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
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            UpdateCategoryDetailsError::ConcurrentModification => Self::conflict(
                "CATEGORY_CONCURRENTLY_MODIFIED",
                "Category was modified concurrently, please retry",
            ),

            UpdateCategoryDetailsError::Domain(source) => {
                Self::unprocessable_entity("CATEGORY_VALIDATION_ERROR", source.to_string())
            }

            UpdateCategoryDetailsError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}
