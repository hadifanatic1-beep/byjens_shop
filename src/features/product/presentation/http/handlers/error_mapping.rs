use crate::{
    features::product::{
        application::{
            AttributeValueRejection, CreateProductError, CreateProductVariantError,
            DeleteProductError, DeleteProductVariantError, GetProductByIdError,
            GetProductBySlugError, GetProductVariantError, ListProductVariantsError,
            ListProductsError, ProductAttributeValueValidationError,
            RemoveProductAttributeValueError, SetProductAttributeValueError,
            UpdateProductDetailsError, UpdateProductVariantError,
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

            CreateProductError::ProductTypeAxisConfigNotPublished => Self::unprocessable_entity(
                "PRODUCT_TYPE_AXIS_CONFIG_NOT_PUBLISHED",
                "Product type has no published axis configuration version",
            ),

            CreateProductError::ProductTypeAxisConfigChanged => Self::conflict(
                "PRODUCT_TYPE_AXIS_CONFIG_CHANGED",
                "Product type axis configuration changed while the product was being created; please retry",
            ),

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

            GetProductByIdError::VariantsUnavailable(source) => {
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

            GetProductBySlugError::VariantsUnavailable(source) => {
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

            ListProductsError::VariantsUnavailable(source) => {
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

            UpdateProductDetailsError::ProductTypeNotFound => {
                Self::unprocessable_entity("PRODUCT_TYPE_NOT_FOUND", "Product type was not found")
            }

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

            DeleteProductError::ProductHasStock => Self::unprocessable_entity(
                "PRODUCT_HAS_STOCK",
                "Product has stock; reduce its stock to zero before deleting it",
            ),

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

const VARIANT_NOT_FOUND_DETAIL: &str = "Product variant was not found";

impl From<CreateProductVariantError> for ApiError {
    fn from(error: CreateProductVariantError) -> Self {
        match error {
            CreateProductVariantError::ProductNotFound => {
                Self::not_found("PRODUCT_NOT_FOUND", PRODUCT_NOT_FOUND_DETAIL)
            }

            CreateProductVariantError::ProductTypeNotFound => {
                Self::unprocessable_entity("PRODUCT_TYPE_NOT_FOUND", "Product type was not found")
            }

            CreateProductVariantError::ProductTypeNotActive => {
                Self::unprocessable_entity("PRODUCT_TYPE_NOT_ACTIVE", "Product type is not active")
            }

            CreateProductVariantError::ProductTypeHasNoVariantAxes => Self::unprocessable_entity(
                "PRODUCT_TYPE_HAS_NO_VARIANT_AXES",
                "Product type has no variant axes",
            ),

            CreateProductVariantError::AttributeNotAxis => Self::unprocessable_entity(
                "VARIANT_ATTRIBUTE_NOT_AXIS",
                "Variant combination contains an attribute that is not a variant axis",
            ),

            CreateProductVariantError::CombinationIncomplete => Self::unprocessable_entity(
                "VARIANT_COMBINATION_INCOMPLETE",
                "Variant combination does not cover every variant axis",
            ),

            CreateProductVariantError::DuplicateAttribute => Self::unprocessable_entity(
                "VARIANT_DUPLICATE_ATTRIBUTE",
                "Variant combination contains the same attribute more than once",
            ),

            CreateProductVariantError::ProductHasAxisValues => Self::unprocessable_entity(
                "PRODUCT_HAS_AXIS_VALUES",
                "Product still has product-level values for variant axis attributes",
            ),

            CreateProductVariantError::ProductHasStock => Self::unprocessable_entity(
                "PRODUCT_HAS_STOCK",
                "Product has stock; reduce its stock to zero before creating the first variant",
            ),

            CreateProductVariantError::VariantAxesChanged => Self::unprocessable_entity(
                "VARIANT_AXES_CHANGED",
                "Variant axes changed while the variant was being created",
            ),

            CreateProductVariantError::CombinationAlreadyExists => Self::conflict(
                "VARIANT_COMBINATION_ALREADY_EXISTS",
                "A variant with this combination already exists for the product",
            ),

            CreateProductVariantError::SkuAlreadyExists => Self::conflict(
                "VARIANT_SKU_ALREADY_EXISTS",
                "A variant with this SKU already exists",
            ),

            CreateProductVariantError::InvalidOption(source) => source.into(),

            CreateProductVariantError::Domain(source) => source.into(),

            CreateProductVariantError::AttributeCatalogUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            CreateProductVariantError::ProductTypeCatalogUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            CreateProductVariantError::UnexpectedProductLoad(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            CreateProductVariantError::Repository(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<AttributeValueRejection> for ApiError {
    fn from(error: AttributeValueRejection) -> Self {
        match error {
            AttributeValueRejection::AttributeNotFound => {
                Self::unprocessable_entity("ATTRIBUTE_NOT_FOUND", "Attribute was not found")
            }

            AttributeValueRejection::AttributeNotActive => {
                Self::unprocessable_entity("ATTRIBUTE_NOT_ACTIVE", "Attribute is not active")
            }

            AttributeValueRejection::AttributeOptionNotFound => Self::unprocessable_entity(
                "ATTRIBUTE_OPTION_NOT_FOUND",
                "Attribute option was not found for this attribute",
            ),

            AttributeValueRejection::AttributeOptionNotActive => Self::unprocessable_entity(
                "ATTRIBUTE_OPTION_NOT_ACTIVE",
                "Attribute option is not active",
            ),

            AttributeValueRejection::OptionsNotSupported => Self::unprocessable_entity(
                "ATTRIBUTE_OPTIONS_NOT_SUPPORTED",
                "Attribute does not support options",
            ),

            AttributeValueRejection::MultiSelectNotSupported => Self::unprocessable_entity(
                "ATTRIBUTE_MULTI_SELECT_NOT_SUPPORTED",
                "Multi-select attributes are not operationally supported",
            ),

            AttributeValueRejection::OptionRequired => Self::unprocessable_entity(
                "ATTRIBUTE_OPTION_REQUIRED",
                "Attribute requires an option value",
            ),

            AttributeValueRejection::InvalidValue => Self::unprocessable_entity(
                "ATTRIBUTE_VALUE_INVALID",
                "Invalid attribute value for this attribute",
            ),
        }
    }
}

impl From<UpdateProductVariantError> for ApiError {
    fn from(error: UpdateProductVariantError) -> Self {
        match error {
            UpdateProductVariantError::VariantNotFound => {
                Self::not_found("VARIANT_NOT_FOUND", VARIANT_NOT_FOUND_DETAIL)
            }

            UpdateProductVariantError::ConcurrentModification => Self::conflict(
                "VARIANT_CONCURRENTLY_MODIFIED",
                "Product variant was modified concurrently, please retry",
            ),

            UpdateProductVariantError::SkuAlreadyExists => Self::conflict(
                "VARIANT_SKU_ALREADY_EXISTS",
                "A variant with this SKU already exists",
            ),

            UpdateProductVariantError::Domain(source) => source.into(),

            UpdateProductVariantError::Repository(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<DeleteProductVariantError> for ApiError {
    fn from(error: DeleteProductVariantError) -> Self {
        match error {
            DeleteProductVariantError::VariantNotFound => {
                Self::not_found("VARIANT_NOT_FOUND", VARIANT_NOT_FOUND_DETAIL)
            }

            DeleteProductVariantError::VariantHasStock => Self::unprocessable_entity(
                "VARIANT_HAS_STOCK",
                "Variant has stock; reduce its stock to zero before deleting it",
            ),

            DeleteProductVariantError::Repository(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<GetProductVariantError> for ApiError {
    fn from(error: GetProductVariantError) -> Self {
        match error {
            GetProductVariantError::VariantNotFound => {
                Self::not_found("VARIANT_NOT_FOUND", VARIANT_NOT_FOUND_DETAIL)
            }

            GetProductVariantError::Repository(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }

            GetProductVariantError::AttributeDetailsUnavailable(source) => {
                Self::internal_server_error().with_internal_detail(source.to_string())
            }
        }
    }
}

impl From<ListProductVariantsError> for ApiError {
    fn from(error: ListProductVariantsError) -> Self {
        Self::internal_server_error().with_internal_detail(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use axum::{http::StatusCode, response::IntoResponse};

    use super::*;

    async fn assert_problem(error: ApiError, status: StatusCode, code: &str) {
        let response = error.into_response();
        assert_eq!(response.status(), status);

        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("error body reads");
        let body: serde_json::Value = serde_json::from_slice(&bytes).expect("error body is JSON");

        assert_eq!(body["code"], code);
    }

    #[tokio::test]
    async fn catalog_invalid_value_maps_to_attribute_value_invalid() {
        assert_problem(
            AttributeValueRejection::InvalidValue.into(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "ATTRIBUTE_VALUE_INVALID",
        )
        .await;
    }

    #[tokio::test]
    async fn product_attribute_invalid_value_maps_to_attribute_value_invalid() {
        assert_problem(
            ProductAttributeValueValidationError::InvalidValue.into(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "ATTRIBUTE_VALUE_INVALID",
        )
        .await;
    }

    #[tokio::test]
    async fn missing_option_still_maps_to_attribute_option_not_found() {
        assert_problem(
            AttributeValueRejection::AttributeOptionNotFound.into(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "ATTRIBUTE_OPTION_NOT_FOUND",
        )
        .await;
    }
}
