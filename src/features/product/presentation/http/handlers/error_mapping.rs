use crate::{
    features::product::{
        application::{
            CreateProductError, DeleteProductError, GetProductByIdError, GetProductBySlugError,
            ListProductsError, ProductAttributeValueValidationError,
            RemoveProductAttributeValueError, SetProductAttributeValueError,
            UpdateProductDetailsError,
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

            CreateProductError::AttributeValue(source) => source.into(),

            CreateProductError::DuplicateSlug => Self::conflict(
                "PRODUCT_SLUG_ALREADY_EXISTS",
                "A product with this slug already exists",
            ),

            CreateProductError::CategoryNotFound => Self::unprocessable_entity(
                "PRODUCT_CATEGORY_NOT_FOUND",
                "Product category was not found",
            ),

            CreateProductError::ProductTypeNotFound => {
                Self::unprocessable_entity("PRODUCT_TYPE_NOT_FOUND", "Product type was not found")
            }

            CreateProductError::ProductTypeNotActive => {
                Self::unprocessable_entity("PRODUCT_TYPE_NOT_ACTIVE", "Product type is not active")
            }

            CreateProductError::RequiredAttributesMissing => Self::unprocessable_entity(
                "PRODUCT_REQUIRED_ATTRIBUTES_MISSING",
                "Required attributes are missing for this product type",
            ),

            CreateProductError::UnexpectedProductTypeCatalog(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            CreateProductError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetProductByIdError> for ApiError {
    fn from(error: GetProductByIdError) -> Self {
        match error {
            GetProductByIdError::AttributeDetailsUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            GetProductByIdError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetProductBySlugError> for ApiError {
    fn from(error: GetProductBySlugError) -> Self {
        match error {
            GetProductBySlugError::AttributeDetailsUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            GetProductBySlugError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<ListProductsError> for ApiError {
    fn from(error: ListProductsError) -> Self {
        match error {
            ListProductsError::AttributeDetailsUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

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

            UpdateProductDetailsError::ProductIsVariable => Self::unprocessable_entity(
                "PRODUCT_IS_VARIABLE",
                "Product has variants; product-level price, stock, currency, and axis values are locked",
            ),

            UpdateProductDetailsError::ProductTypeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_NOT_FOUND",
                "Product type was not found",
            ),

            UpdateProductDetailsError::UnexpectedProductTypeCatalog(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            UpdateProductDetailsError::CategoryNotFound => Self::unprocessable_entity(
                "PRODUCT_CATEGORY_NOT_FOUND",
                "Product category was not found",
            ),

            UpdateProductDetailsError::ConcurrentModification => Self::conflict(
                "PRODUCT_CONCURRENTLY_MODIFIED",
                "Product was modified concurrently, please retry",
            ),

            UpdateProductDetailsError::Domain(source) => source.into(),

            UpdateProductDetailsError::AttributeDetailsUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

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

impl From<ProductAttributeValueValidationError> for ApiError {
    fn from(error: ProductAttributeValueValidationError) -> Self {
        match error {
            ProductAttributeValueValidationError::AttributeNotFound => {
                Self::unprocessable_entity("ATTRIBUTE_NOT_FOUND", "Attribute was not found")
            }

            ProductAttributeValueValidationError::AttributeNotAllowedForProductType => {
                Self::unprocessable_entity(
                    "ATTRIBUTE_NOT_ALLOWED_FOR_PRODUCT_TYPE",
                    "Attribute does not belong to the product type",
                )
            }

            ProductAttributeValueValidationError::AttributeNotActive => {
                Self::unprocessable_entity("ATTRIBUTE_NOT_ACTIVE", "Attribute is not active")
            }

            ProductAttributeValueValidationError::AttributeOptionNotFound => {
                Self::unprocessable_entity(
                    "ATTRIBUTE_OPTION_NOT_FOUND",
                    "Attribute option was not found for this attribute",
                )
            }

            ProductAttributeValueValidationError::AttributeOptionNotActive => {
                Self::unprocessable_entity(
                    "ATTRIBUTE_OPTION_NOT_ACTIVE",
                    "Attribute option is not active",
                )
            }

            ProductAttributeValueValidationError::OptionsNotSupported => {
                Self::unprocessable_entity(
                    "ATTRIBUTE_OPTIONS_NOT_SUPPORTED",
                    "Attribute does not support options",
                )
            }

            ProductAttributeValueValidationError::MultiSelectNotSupported => {
                Self::unprocessable_entity(
                    "ATTRIBUTE_MULTI_SELECT_NOT_SUPPORTED",
                    "Multi-select attributes are not operationally supported",
                )
            }

            ProductAttributeValueValidationError::OptionRequired => Self::unprocessable_entity(
                "ATTRIBUTE_OPTION_REQUIRED",
                "An option must be selected for this attribute",
            ),

            ProductAttributeValueValidationError::InvalidValue => Self::unprocessable_entity(
                "ATTRIBUTE_VALUE_INVALID",
                "Invalid attribute value for this attribute",
            ),

            ProductAttributeValueValidationError::Domain(source) => source.into(),

            ProductAttributeValueValidationError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<SetProductAttributeValueError> for ApiError {
    fn from(error: SetProductAttributeValueError) -> Self {
        match error {
            SetProductAttributeValueError::ProductNotFound => {
                Self::not_found("PRODUCT_NOT_FOUND", PRODUCT_NOT_FOUND_DETAIL)
            }

            SetProductAttributeValueError::ConcurrentModification => Self::conflict(
                "PRODUCT_CONCURRENTLY_MODIFIED",
                "Product was modified concurrently, please retry",
            ),

            SetProductAttributeValueError::ProductTypeNotFound => {
                Self::unprocessable_entity("PRODUCT_TYPE_NOT_FOUND", "Product type was not found")
            }

            SetProductAttributeValueError::ProductIsVariable => Self::unprocessable_entity(
                "PRODUCT_IS_VARIABLE",
                "Product has variants; its axis values are managed by its variants",
            ),

            SetProductAttributeValueError::ProductTypeNotActive => {
                Self::unprocessable_entity("PRODUCT_TYPE_NOT_ACTIVE", "Product type is not active")
            }

            SetProductAttributeValueError::UnexpectedProductTypeCatalog(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            SetProductAttributeValueError::AttributeValue(source) => source.into(),

            SetProductAttributeValueError::AttributeDetailsUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            SetProductAttributeValueError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<RemoveProductAttributeValueError> for ApiError {
    fn from(error: RemoveProductAttributeValueError) -> Self {
        match error {
            RemoveProductAttributeValueError::ProductNotFound => {
                Self::not_found("PRODUCT_NOT_FOUND", PRODUCT_NOT_FOUND_DETAIL)
            }

            RemoveProductAttributeValueError::ConcurrentModification => Self::conflict(
                "PRODUCT_CONCURRENTLY_MODIFIED",
                "Product was modified concurrently, please retry",
            ),

            RemoveProductAttributeValueError::ProductIsVariable => Self::unprocessable_entity(
                "PRODUCT_IS_VARIABLE",
                "Product has variants; its axis values are managed by its variants",
            ),

            RemoveProductAttributeValueError::AttributeValueNotFound => Self::not_found(
                "PRODUCT_ATTRIBUTE_VALUE_NOT_FOUND",
                "Attribute value was not found for this product",
            ),

            RemoveProductAttributeValueError::Domain(source) => source.into(),

            RemoveProductAttributeValueError::AttributeDetailsUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            RemoveProductAttributeValueError::RequiredAttributeCannotBeRemoved => {
                Self::unprocessable_entity(
                    "PRODUCT_REQUIRED_ATTRIBUTE_CANNOT_BE_REMOVED",
                    "Required attributes cannot be removed from a product",
                )
            }

            RemoveProductAttributeValueError::UnexpectedProductTypeCatalog(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            RemoveProductAttributeValueError::Unexpected(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}
