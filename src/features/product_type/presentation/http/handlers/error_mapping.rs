use crate::{
    features::product_type::{
        application::{
            ActivateProductTypeError, AddAxisToAxisConfigError, ArchiveProductTypeError,
            AttachAttributeToProductTypeError, CreateAxisConfigDraftError, CreateProductTypeError,
            DetachAttributeFromProductTypeError, GetAxisConfigVersionError,
            GetCurrentAxisConfigVersionError, GetProductTypeByCodeError, GetProductTypeByIdError,
            ListAxisConfigVersionsError, ListProductTypeAttributesError, ListProductTypesError,
            RemoveAxisFromAxisConfigError, SealAxisConfigVersionError,
            UpdateProductTypeDetailsError,
            ports::{
                AttributeCatalogError, AxisConfigRepositoryError, ProductTypeReadRepositoryError,
                ProductTypeRepositoryError,
            },
        },
        domain::{AxisConfigError, ProductTypeError},
    },
    shared::http::error::ApiError,
};

const PRODUCT_TYPE_NOT_FOUND_DETAIL: &str = "Product type was not found";
const PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND_DETAIL: &str =
    "Attribute is not attached to this product type";
const AXIS_CONFIG_VERSION_NOT_FOUND_DETAIL: &str = "Axis configuration version was not found";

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

            ProductTypeRepositoryError::AttributeReferencedByAxisConfig => {
                Self::unprocessable_entity(
                    "PRODUCT_TYPE_ATTRIBUTE_REFERENCED_BY_AXIS_CONFIG",
                    "Attribute is referenced by an axis configuration version and cannot be detached",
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

// --------------------------------------------------
// Axis configuration errors
// --------------------------------------------------

impl From<AxisConfigError> for ApiError {
    fn from(error: AxisConfigError) -> Self {
        match error {
            AxisConfigError::AlreadySealed => Self::conflict(
                "PRODUCT_TYPE_AXIS_CONFIG_SEALED",
                "Axis configuration version is already sealed",
            ),

            AxisConfigError::DuplicateAxis => Self::conflict(
                "PRODUCT_TYPE_AXIS_CONFIG_DUPLICATE_AXIS",
                "Attribute is already an axis in this axis configuration version",
            ),

            AxisConfigError::AxisNotFound => Self::not_found(
                "PRODUCT_TYPE_AXIS_CONFIG_AXIS_NOT_FOUND",
                "Attribute is not an axis in this axis configuration version",
            ),

            other => Self::unprocessable_entity(
                "PRODUCT_TYPE_AXIS_CONFIG_INVALID",
                other.to_string(),
            ),
        }
    }
}

impl From<AxisConfigRepositoryError> for ApiError {
    fn from(error: AxisConfigRepositoryError) -> Self {
        match error {
            AxisConfigRepositoryError::NotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            AxisConfigRepositoryError::VersionNotFound => Self::not_found(
                "PRODUCT_TYPE_AXIS_CONFIG_VERSION_NOT_FOUND",
                AXIS_CONFIG_VERSION_NOT_FOUND_DETAIL,
            ),

            AxisConfigRepositoryError::ProductTypeArchived => {
                Self::conflict("PRODUCT_TYPE_ARCHIVED", "Product type is archived")
            }

            AxisConfigRepositoryError::DraftAlreadyExists => Self::conflict(
                "PRODUCT_TYPE_AXIS_CONFIG_DRAFT_ALREADY_EXISTS",
                "An axis configuration draft already exists for this product type",
            ),

            AxisConfigRepositoryError::VersionAlreadySealed => Self::conflict(
                "PRODUCT_TYPE_AXIS_CONFIG_SEALED",
                "Axis configuration version is already sealed",
            ),

            AxisConfigRepositoryError::DuplicateAxis => Self::conflict(
                "PRODUCT_TYPE_AXIS_CONFIG_DUPLICATE_AXIS",
                "Attribute is already an axis in this axis configuration version",
            ),

            AxisConfigRepositoryError::AxisNotFound => Self::not_found(
                "PRODUCT_TYPE_AXIS_CONFIG_AXIS_NOT_FOUND",
                "Attribute is not an axis in this axis configuration version",
            ),

            AxisConfigRepositoryError::AttributeNotLinked => Self::unprocessable_entity(
                "PRODUCT_TYPE_ATTRIBUTE_NOT_LINKED",
                PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND_DETAIL,
            ),

            AxisConfigRepositoryError::AxisAttributeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_AXIS_ATTRIBUTE_NOT_FOUND",
                "An axis attribute was not found",
            ),

            AxisConfigRepositoryError::AxisAttributeNotActive => Self::unprocessable_entity(
                "PRODUCT_TYPE_AXIS_ATTRIBUTE_NOT_ACTIVE",
                "Axis attributes must be active to seal the axis configuration",
            ),

            AxisConfigRepositoryError::AxisAttributeNotSelect => Self::unprocessable_entity(
                "PRODUCT_TYPE_AXIS_ATTRIBUTE_NOT_SELECT",
                "Axis attributes must be select attributes",
            ),

            AxisConfigRepositoryError::AxisAttributeNoActiveOptions => {
                Self::unprocessable_entity(
                    "PRODUCT_TYPE_AXIS_ATTRIBUTE_NO_ACTIVE_OPTIONS",
                    "A select axis attribute must have at least one active option",
                )
            }

            AxisConfigRepositoryError::Domain(source) => source.into(),

            other @ (AxisConfigRepositoryError::InvalidStoredData(_)
            | AxisConfigRepositoryError::Storage(_)) => {
                Self::internal_server_error().with_internal_detail(other.to_string())
            }
        }
    }
}

impl From<CreateAxisConfigDraftError> for ApiError {
    fn from(error: CreateAxisConfigDraftError) -> Self {
        match error {
            CreateAxisConfigDraftError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            CreateAxisConfigDraftError::ProductTypeArchived => {
                Self::conflict("PRODUCT_TYPE_ARCHIVED", "Product type is archived")
            }

            CreateAxisConfigDraftError::ProductTypeRepository(source) => source.into(),
            CreateAxisConfigDraftError::AxisConfigRepository(source) => source.into(),
        }
    }
}

impl From<AddAxisToAxisConfigError> for ApiError {
    fn from(error: AddAxisToAxisConfigError) -> Self {
        match error {
            AddAxisToAxisConfigError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            AddAxisToAxisConfigError::ProductTypeArchived => {
                Self::conflict("PRODUCT_TYPE_ARCHIVED", "Product type is archived")
            }

            AddAxisToAxisConfigError::AttributeNotFound => Self::unprocessable_entity(
                "PRODUCT_TYPE_ATTRIBUTE_NOT_FOUND",
                "Attribute was not found",
            ),

            AddAxisToAxisConfigError::AxisAttributeNotSelect => Self::unprocessable_entity(
                "PRODUCT_TYPE_AXIS_ATTRIBUTE_NOT_SELECT",
                "Axis attributes must be select attributes",
            ),

            AddAxisToAxisConfigError::AttributeCatalogUnavailable(source) => source.into(),

            AddAxisToAxisConfigError::ProductTypeRepository(source) => source.into(),
            AddAxisToAxisConfigError::AxisConfigRepository(source) => source.into(),
        }
    }
}

impl From<RemoveAxisFromAxisConfigError> for ApiError {
    fn from(error: RemoveAxisFromAxisConfigError) -> Self {
        match error {
            RemoveAxisFromAxisConfigError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            RemoveAxisFromAxisConfigError::ProductTypeArchived => {
                Self::conflict("PRODUCT_TYPE_ARCHIVED", "Product type is archived")
            }

            RemoveAxisFromAxisConfigError::ProductTypeRepository(source) => source.into(),
            RemoveAxisFromAxisConfigError::AxisConfigRepository(source) => source.into(),
        }
    }
}

impl From<SealAxisConfigVersionError> for ApiError {
    fn from(error: SealAxisConfigVersionError) -> Self {
        match error {
            SealAxisConfigVersionError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            SealAxisConfigVersionError::ProductTypeRepository(source) => source.into(),
            SealAxisConfigVersionError::AxisConfigRepository(source) => source.into(),
        }
    }
}

impl From<GetAxisConfigVersionError> for ApiError {
    fn from(error: GetAxisConfigVersionError) -> Self {
        match error {
            GetAxisConfigVersionError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            GetAxisConfigVersionError::VersionNotFound => Self::not_found(
                "PRODUCT_TYPE_AXIS_CONFIG_VERSION_NOT_FOUND",
                AXIS_CONFIG_VERSION_NOT_FOUND_DETAIL,
            ),

            GetAxisConfigVersionError::Repository(source) => source.into(),
        }
    }
}

impl From<GetCurrentAxisConfigVersionError> for ApiError {
    fn from(error: GetCurrentAxisConfigVersionError) -> Self {
        match error {
            GetCurrentAxisConfigVersionError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            GetCurrentAxisConfigVersionError::NoCurrentVersion => Self::not_found(
                "PRODUCT_TYPE_AXIS_CONFIG_NOT_FOUND",
                "Product type has no current axis configuration version",
            ),

            GetCurrentAxisConfigVersionError::Repository(source) => source.into(),
        }
    }
}

impl From<ListAxisConfigVersionsError> for ApiError {
    fn from(error: ListAxisConfigVersionsError) -> Self {
        match error {
            ListAxisConfigVersionsError::ProductTypeNotFound => {
                Self::not_found("PRODUCT_TYPE_NOT_FOUND", PRODUCT_TYPE_NOT_FOUND_DETAIL)
            }

            ListAxisConfigVersionsError::Repository(source) => source.into(),
        }
    }
}
