use std::collections::HashSet;

use thiserror::Error;

use crate::{
    features::product::{
        application::{
            dtos::ProductAttributeValueInput,
            ports::{
                AttributeCatalog, AttributeCatalogError, AttributeValueCandidate,
                AttributeValueRejection, ValidatedAttributeValue,
            },
        },
        domain::{ProductAttributeValue, ProductError},
    },
    shared::kernel::{AttributeId, AttributeOptionId},
};

#[derive(Debug, Error)]
pub enum ProductAttributeValueValidationError {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error("Attribute is not active")]
    AttributeNotActive,

    #[error("Attribute option was not found for this attribute")]
    AttributeOptionNotFound,

    #[error("Attribute option is not active")]
    AttributeOptionNotActive,

    #[error("Attribute does not support options")]
    OptionsNotSupported,

    #[error("Attribute requires an option value")]
    OptionRequired,

    #[error("Invalid attribute value for this attribute")]
    InvalidValue,

    #[error(transparent)]
    Domain(#[from] ProductError),

    #[error("Unexpected error while loading attribute")]
    Unexpected(#[source] AttributeCatalogError),
}

impl From<AttributeValueRejection> for ProductAttributeValueValidationError {
    fn from(rejection: AttributeValueRejection) -> Self {
        match rejection {
            AttributeValueRejection::AttributeNotFound => Self::AttributeNotFound,
            AttributeValueRejection::AttributeNotActive => Self::AttributeNotActive,
            AttributeValueRejection::AttributeOptionNotFound => Self::AttributeOptionNotFound,
            AttributeValueRejection::AttributeOptionNotActive => Self::AttributeOptionNotActive,
            AttributeValueRejection::OptionsNotSupported => Self::OptionsNotSupported,
            AttributeValueRejection::OptionRequired => Self::OptionRequired,
            AttributeValueRejection::InvalidValue => Self::InvalidValue,
        }
    }
}

/// Builds a product attribute value from an input pair.
///
/// Product's own responsibilities are only these: the input must carry
/// exactly one of `option_id` / `value` (its DTO shape), and the
/// validated outcome is turned into the product domain value. Every
/// rule concerning the attribute or its options — existence, activity,
/// option membership, data-kind parsing and normalization — is decided
/// by the attribute feature behind the `AttributeCatalog` port; product
/// merely translates rejections into its own errors.
pub(crate) async fn build_product_attribute_value(
    attribute_catalog: &dyn AttributeCatalog,
    attribute_id: AttributeId,
    option_id: Option<AttributeOptionId>,
    value: Option<String>,
) -> Result<ProductAttributeValue, ProductAttributeValueValidationError> {
    let candidate = match (option_id, value) {
        (Some(option_id), None) => AttributeValueCandidate::OptionValue(option_id),
        (None, Some(value)) => AttributeValueCandidate::FreeValue(value),
        _ => return Err(ProductAttributeValueValidationError::InvalidValue),
    };

    let validated = attribute_catalog
        .validate_attribute_value(attribute_id, candidate)
        .await
        .map_err(|error| match error {
            AttributeCatalogError::Rejected(rejection) => rejection.into(),
            other => ProductAttributeValueValidationError::Unexpected(other),
        })?;

    Ok(match validated {
        ValidatedAttributeValue::OptionValue(option_id) => {
            ProductAttributeValue::with_option(attribute_id, option_id)
        }
        ValidatedAttributeValue::FreeValue(value) => {
            ProductAttributeValue::with_value(attribute_id, value)?
        }
    })
}

/// Validates a list of attribute value inputs, rejecting duplicates.
///
/// The returned values keep the order of the inputs.
pub(crate) async fn build_product_attribute_values(
    attribute_catalog: &dyn AttributeCatalog,
    inputs: Vec<ProductAttributeValueInput>,
) -> Result<Vec<ProductAttributeValue>, ProductAttributeValueValidationError> {
    let mut seen_attribute_ids = HashSet::new();

    for input in &inputs {
        if !seen_attribute_ids.insert(input.attribute_id) {
            return Err(ProductError::DuplicateAttributeValue.into());
        }
    }

    let mut values = Vec::with_capacity(inputs.len());

    for input in inputs {
        let value = build_product_attribute_value(
            attribute_catalog,
            input.attribute_id,
            input.option_id,
            input.value,
        )
        .await?;

        values.push(value);
    }

    Ok(values)
}
