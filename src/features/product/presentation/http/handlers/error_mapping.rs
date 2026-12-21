use crate::{
    features::product::{
        application::{
            CreateProductError, DeleteProductError, GetProductByIdError, GetProductBySlugError,
            ListProductsError, UpdateProductDetailsError,
        },
        domain::ProductError,
    },
    shared::http::error::ApiError,
};

const PRODUCT_NOT_FOUND_DETAIL: &str = "Product was not found";

impl From<ProductError> for ApiError {
    fn from(error: ProductError) -> Self {
        Self::unprocessable_entity("PRODUCT_INVALID", error.to_string())
    }
}

impl From<CreateProductError> for ApiError {
    fn from(error: CreateProductError) -> Self {
        match error {
            CreateProductError::Domain(source) => source.into(),

            CreateProductError::DuplicateSlug => Self::conflict(
                "PRODUCT_SLUG_ALREADY_EXISTS",
                "A product with this slug already exists",
            ),

            CreateProductError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetProductByIdError> for ApiError {
    fn from(error: GetProductByIdError) -> Self {
        match error {
            GetProductByIdError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetProductBySlugError> for ApiError {
    fn from(error: GetProductBySlugError) -> Self {
        match error {
            GetProductBySlugError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<ListProductsError> for ApiError {
    fn from(error: ListProductsError) -> Self {
        match error {
            ListProductsError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<UpdateProductDetailsError> for ApiError {
    fn from(error: UpdateProductDetailsError) -> Self {
        match error {
            UpdateProductDetailsError::ProductNotFound => {
                Self::not_found("PRODUCT_NOT_FOUND", PRODUCT_NOT_FOUND_DETAIL)
            }

            UpdateProductDetailsError::DuplicateSlug => {
                Self::conflict("PRODUCT_SLUG_ALREADY_EXISTS", "Product slug already exists")
            }

            UpdateProductDetailsError::Domain(source) => source.into(),

            UpdateProductDetailsError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<DeleteProductError> for ApiError {
    fn from(error: DeleteProductError) -> Self {
        match error {
            DeleteProductError::ProductNotFound => {
                Self::not_found("PRODUCT_NOT_FOUND", PRODUCT_NOT_FOUND_DETAIL)
            }

            DeleteProductError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}
