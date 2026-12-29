use crate::{
    features::product_type::{
        application::{
            ActivateProductTypeError, ArchiveProductTypeError, AttachAttributeToProductTypeError,
            CreateProductTypeError, DetachAttributeFromProductTypeError, GetProductTypeByCodeError,
            GetProductTypeByIdError, ListProductTypeAttributesError, ListProductTypesError,
            UpdateProductTypeDetailsError,
            ports::{
                AttributeCatalogError, ProductTypeReadRepositoryError, ProductTypeRepositoryError,
            },
        },
        domain::ProductTypeError,
    },
    shared::http::error::ApiError,
};

const PRODUCT_TYPE_NOT_FOUND_DETAIL: &str = "Product type was not found";
const PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND_DETAIL: &str =
    "Attribute is not attached to this product type";

impl From<ProductTypeError> for ApiError {
    fn from(error: ProductTypeError) -> Self {
        Self::unprocessable_entity("PRODUCT_TYPE_INVALID", error.to_string())
    }
}

impl From<ProductTypeRepositoryError> for ApiError {
    fn from(error: ProductTypeRepositoryError) -> Self {
        match error {
            ProductTypeRepositoryError::DuplicateCode => Self::conflict(
                "PRODUCT_TYPE_CODE_ALREADY_EXISTS",
                "A product type with this code already exists",
            ),

            ProductTypeRepositoryError::NotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            ProductTypeRepositoryError::Conflict => Self::conflict(
                "PRODUCT_TYPE_CONCURRENTLY_MODIFIED",
                "The product type changed while this request was being processed; reload it and retry",
            ),

            ProductTypeRepositoryError::DuplicateAttributeLink => Self::conflict(
                "PRODUCT_TYPE_ATTRIBUTE_ALREADY_EXISTS",
                "Attribute is already attached to this product type",
            ),

            ProductTypeRepositoryError::AttributeLinkNotFound => Self::not_found(
                "PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND",
                PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND_DETAIL,
            ),

            ProductTypeRepositoryError::AttributeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND",
                "Attribute was not found",
            ),

            ProductTypeRepositoryError::ProductTypeArchived => {
                Self::conflict("PRODUCT_TYPE_ARCHIVED", "Product type is archived")
            }

            ProductTypeRepositoryError::ProductTypeHasVariants => Self::unprocessable_entity(
                "PRODUCT_TYPE_HAS_VARIANTS",
                "Product type has variants; its variant axis configuration cannot change",
            ),

            ProductTypeRepositoryError::LinkedAttributeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_FOUND",
                "A linked attribute was not found",
            ),

            ProductTypeRepositoryError::LinkedAttributeNotActive => Self::unprocessable_entity(
                "PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_ACTIVE",
                "Linked variant-axis and required attributes must be active",
            ),

            ProductTypeRepositoryError::VariantAxisRequiresSelectAttribute => {
                Self::unprocessable_entity(
                    "PRODUCT_TYPE_ATTRIBUTE_NOT_SELECT",
                    "Only select attributes can be variant axes",
                )
            }

            ProductTypeRepositoryError::Domain(source) => source.into(),

            other @ (ProductTypeRepositoryError::InvalidStoredData(_)
            | ProductTypeRepositoryError::Storage(_)) => {
                Self::internal_server_error().with_internal_detail(other.to_string())
            }
        }
    }
}

impl From<ProductTypeReadRepositoryError> for ApiError {
    fn from(error: ProductTypeReadRepositoryError) -> Self {
        Self::internal_server_error().with_internal_detail(error.to_string())
    }
}

impl From<AttributeCatalogError> for ApiError {
    fn from(error: AttributeCatalogError) -> Self {
        Self::internal_server_error().with_internal_detail(error.to_string())
    }
}

// --------------------------------------------------
// Use case errors
// --------------------------------------------------

impl From<CreateProductTypeError> for ApiError {
    fn from(error: CreateProductTypeError) -> Self {
        match error {
            CreateProductTypeError::Domain(source) => source.into(),
            CreateProductTypeError::Repository(source) => source.into(),
        }
    }
}

impl From<GetProductTypeByIdError> for ApiError {
    fn from(error: GetProductTypeByIdError) -> Self {
        match error {
            GetProductTypeByIdError::Repository(source) => source.into(),
        }
    }
}

impl From<GetProductTypeByCodeError> for ApiError {
    fn from(error: GetProductTypeByCodeError) -> Self {
        match error {
            GetProductTypeByCodeError::NotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            GetProductTypeByCodeError::Repository(source) => source.into(),
        }
    }
}

impl From<ListProductTypesError> for ApiError {
    fn from(error: ListProductTypesError) -> Self {
        match error {
            ListProductTypesError::Repository(source) => source.into(),
        }
    }
}

impl From<UpdateProductTypeDetailsError> for ApiError {
    fn from(error: UpdateProductTypeDetailsError) -> Self {
        match error {
            UpdateProductTypeDetailsError::NotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            UpdateProductTypeDetailsError::Domain(source) => source.into(),
            UpdateProductTypeDetailsError::Repository(source) => source.into(),
        }
    }
}

impl From<ActivateProductTypeError> for ApiError {
    fn from(error: ActivateProductTypeError) -> Self {
        match error {
            ActivateProductTypeError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            ActivateProductTypeError::LinkedAttributeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_FOUND",
                "A linked attribute was not found",
            ),

            ActivateProductTypeError::LinkedAttributeNotActive => Self::unprocessable_entity(
                "PRODUCT_TYPE_LINKED_ATTRIBUTE_NOT_ACTIVE",
                "Linked variant-axis and required attributes must be active",
            ),

            ActivateProductTypeError::VariantAxisRequiresSelectAttribute => {
                Self::unprocessable_entity(
                    "PRODUCT_TYPE_ATTRIBUTE_NOT_SELECT",
                    "Only select attributes can be variant axes",
                )
            }

            ActivateProductTypeError::Domain(source) => source.into(),
            ActivateProductTypeError::Repository(source) => source.into(),
        }
    }
}

impl From<ArchiveProductTypeError> for ApiError {
    fn from(error: ArchiveProductTypeError) -> Self {
        match error {
            ArchiveProductTypeError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            ArchiveProductTypeError::Domain(source) => source.into(),
            ArchiveProductTypeError::Repository(source) => source.into(),
        }
    }
}

impl From<AttachAttributeToProductTypeError> for ApiError {
    fn from(error: AttachAttributeToProductTypeError) -> Self {
        match error {
            AttachAttributeToProductTypeError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            AttachAttributeToProductTypeError::ProductTypeArchived => {
                Self::conflict("PRODUCT_TYPE_ARCHIVED", "Product type is archived")
            }

            AttachAttributeToProductTypeError::AttributeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND",
                "Attribute was not found",
            ),

            AttachAttributeToProductTypeError::AttributeArchived => Self::unprocessable_entity(
                "PRODUCT_TYPE_ATTRIBUTE_ARCHIVED",
                "Archived attributes cannot be attached to a product type",
            ),

            AttachAttributeToProductTypeError::VariantAxisRequiresSelectAttribute => {
                Self::unprocessable_entity(
                    "PRODUCT_TYPE_ATTRIBUTE_NOT_SELECT",
                    "Only select attributes can be variant axes",
                )
            }

            AttachAttributeToProductTypeError::AttributeCatalogUnavailable(source) => source.into(),

            AttachAttributeToProductTypeError::Repository(source) => source.into(),
        }
    }
}

impl From<DetachAttributeFromProductTypeError> for ApiError {
    fn from(error: DetachAttributeFromProductTypeError) -> Self {
        match error {
            DetachAttributeFromProductTypeError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            DetachAttributeFromProductTypeError::ProductTypeArchived => {
                Self::conflict("PRODUCT_TYPE_ARCHIVED", "Product type is archived")
            }

            DetachAttributeFromProductTypeError::Repository(source) => source.into(),
        }
    }
}

impl From<ListProductTypeAttributesError> for ApiError {
    fn from(error: ListProductTypeAttributesError) -> Self {
        match error {
            ListProductTypeAttributesError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            ListProductTypeAttributesError::AttributeCatalogUnavailable(source) => source.into(),

            ListProductTypeAttributesError::Repository(source) => source.into(),
        }
    }
}
