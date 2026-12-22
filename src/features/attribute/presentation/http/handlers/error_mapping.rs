use crate::{
    features::attribute::{
        application::{
            ports::{AttributeReadRepositoryError, AttributeRepositoryError},
            use_cases::{
                activate_attribute::ActivateAttributeError,
                activate_attribute_option::ActivateAttributeOptionError,
                add_attribute_option::AddAttributeOptionError,
                archive_attribute::ArchiveAttributeError,
                change_attribute_unit::ChangeAttributeUnitError,
                create_attribute::CreateAttributeError,
                deactivate_attribute_option::DeactivateAttributeOptionError,
                get_attribute_by_code::GetAttributeByCodeError,
                get_attribute_by_id::GetAttributeByIdError, list_attributes::ListAttributesError,
                reorder_attribute_options::ReorderAttributeOptionsError,
                update_attribute_details::UpdateAttributeDetailsError,
                update_attribute_option_details::UpdateAttributeOptionDetailsError,
            },
        },
        domain::error::AttributeError,
    },
    shared::http::error::ApiError,
};

const ATTRIBUTE_NOT_FOUND_DETAIL: &str = "Attribute was not found";

impl From<AttributeError> for ApiError {
    fn from(error: AttributeError) -> Self {
        Self::unprocessable_entity("ATTRIBUTE_INVALID", error.to_string())
    }
}

impl From<AttributeRepositoryError> for ApiError {
    fn from(error: AttributeRepositoryError) -> Self {
        match error {
            AttributeRepositoryError::DuplicateCode => Self::conflict(
                "ATTRIBUTE_CODE_ALREADY_EXISTS",
                "An attribute with this code already exists",
            ),

            AttributeRepositoryError::DuplicateOptionCode => Self::conflict(
                "ATTRIBUTE_OPTION_CODE_ALREADY_EXISTS",
                "An attribute option with this code already exists",
            ),

            AttributeRepositoryError::DuplicateOptionSortOrder => Self::conflict(
                "ATTRIBUTE_OPTION_SORT_ORDER_CONFLICT",
                "Attribute option sort order already exists",
            ),

            AttributeRepositoryError::NotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            AttributeRepositoryError::Conflict => Self::conflict(
                "ATTRIBUTE_CONCURRENTLY_MODIFIED",
                "The attribute changed while this request was being processed; reload it and retry",
            ),

            AttributeRepositoryError::Domain(source) => source.into(),

            other @ (AttributeRepositoryError::InvalidStoredData(_)
            | AttributeRepositoryError::Storage(_)) => {
                Self::internal_server_error().with_internal_detail(other.to_string())
            }
        }
    }
}

impl From<AttributeReadRepositoryError> for ApiError {
    fn from(error: AttributeReadRepositoryError) -> Self {
        Self::internal_server_error().with_internal_detail(error.to_string())
    }
}

// --------------------------------------------------
// Use case errors
// --------------------------------------------------

impl From<CreateAttributeError> for ApiError {
    fn from(error: CreateAttributeError) -> Self {
        match error {
            CreateAttributeError::Domain(source) => source.into(),
            CreateAttributeError::Repository(source) => source.into(),
        }
    }
}

impl From<GetAttributeByIdError> for ApiError {
    fn from(error: GetAttributeByIdError) -> Self {
        match error {
            GetAttributeByIdError::Repository(source) => source.into(),
        }
    }
}

impl From<GetAttributeByCodeError> for ApiError {
    fn from(error: GetAttributeByCodeError) -> Self {
        match error {
            GetAttributeByCodeError::NotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            GetAttributeByCodeError::Repository(source) => source.into(),
        }
    }
}

impl From<ListAttributesError> for ApiError {
    fn from(error: ListAttributesError) -> Self {
        match error {
            ListAttributesError::Repository(source) => source.into(),
        }
    }
}

impl From<UpdateAttributeDetailsError> for ApiError {
    fn from(error: UpdateAttributeDetailsError) -> Self {
        match error {
            UpdateAttributeDetailsError::NotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            UpdateAttributeDetailsError::Domain(source) => source.into(),
            UpdateAttributeDetailsError::Repository(source) => source.into(),
        }
    }
}

impl From<ChangeAttributeUnitError> for ApiError {
    fn from(error: ChangeAttributeUnitError) -> Self {
        match error {
            ChangeAttributeUnitError::NotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            ChangeAttributeUnitError::Domain(source) => source.into(),
            ChangeAttributeUnitError::Repository(source) => source.into(),
        }
    }
}

impl From<ActivateAttributeError> for ApiError {
    fn from(error: ActivateAttributeError) -> Self {
        match error {
            ActivateAttributeError::AttributeNotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            ActivateAttributeError::Domain(source) => source.into(),
            ActivateAttributeError::Repository(source) => source.into(),
        }
    }
}

impl From<ArchiveAttributeError> for ApiError {
    fn from(error: ArchiveAttributeError) -> Self {
        match error {
            ArchiveAttributeError::AttributeNotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            ArchiveAttributeError::Domain(source) => source.into(),
            ArchiveAttributeError::Repository(source) => source.into(),
        }
    }
}

impl From<AddAttributeOptionError> for ApiError {
    fn from(error: AddAttributeOptionError) -> Self {
        match error {
            AddAttributeOptionError::AttributeNotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            AddAttributeOptionError::Domain(source) => source.into(),
            AddAttributeOptionError::Repository(source) => source.into(),
        }
    }
}

impl From<UpdateAttributeOptionDetailsError> for ApiError {
    fn from(error: UpdateAttributeOptionDetailsError) -> Self {
        match error {
            UpdateAttributeOptionDetailsError::AttributeNotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            UpdateAttributeOptionDetailsError::Domain(source) => source.into(),
            UpdateAttributeOptionDetailsError::Repository(source) => source.into(),
        }
    }
}

impl From<ActivateAttributeOptionError> for ApiError {
    fn from(error: ActivateAttributeOptionError) -> Self {
        match error {
            ActivateAttributeOptionError::AttributeNotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            ActivateAttributeOptionError::Domain(source) => source.into(),
            ActivateAttributeOptionError::Repository(source) => source.into(),
        }
    }
}

impl From<DeactivateAttributeOptionError> for ApiError {
    fn from(error: DeactivateAttributeOptionError) -> Self {
        match error {
            DeactivateAttributeOptionError::AttributeNotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            DeactivateAttributeOptionError::Domain(source) => source.into(),
            DeactivateAttributeOptionError::Repository(source) => source.into(),
        }
    }
}

impl From<ReorderAttributeOptionsError> for ApiError {
    fn from(error: ReorderAttributeOptionsError) -> Self {
        match error {
            ReorderAttributeOptionsError::AttributeNotFound => {
                Self::not_found("ATTRIBUTE_NOT_FOUND", ATTRIBUTE_NOT_FOUND_DETAIL)
            }

            ReorderAttributeOptionsError::Repository(source) => source.into(),
        }
    }
}
