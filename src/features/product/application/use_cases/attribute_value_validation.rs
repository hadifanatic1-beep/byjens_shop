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
    #[error("Attribute does not belong to the product type")]
    AttributeNotAllowedForProductType,
    #[error("Attribute is not active")]
    AttributeNotActive,
    #[error("Attribute option was not found for this attribute")]
    AttributeOptionNotFound,
    #[error("Attribute option is not active")]
    AttributeOptionNotActive,
    #[error("Attribute does not support options")]
    OptionsNotSupported,
    #[error("Multi-select attributes are not operationally supported")]
    MultiSelectNotSupported,
    #[error("Attribute requires an option value")]
    OptionRequired,
    #[error("Invalid attribute value for this attribute")]
    InvalidValue,
    #[error(transparent)]
    Domain(#[from] ProductError),
    #[error("Unexpected error while validating attributes")]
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
            AttributeValueRejection::MultiSelectNotSupported => Self::MultiSelectNotSupported,
            AttributeValueRejection::OptionRequired => Self::OptionRequired,
            AttributeValueRejection::InvalidValue => Self::InvalidValue,
        }
    }
}

fn into_candidate(
    option_id: Option<AttributeOptionId>,
    value: Option<String>,
) -> Result<AttributeValueCandidate, ProductAttributeValueValidationError> {
    match (option_id, value) {
        (Some(option_id), None) => Ok(AttributeValueCandidate::OptionValue(option_id)),
        (None, Some(value)) => Ok(AttributeValueCandidate::FreeValue(value)),
        _ => Err(ProductAttributeValueValidationError::InvalidValue),
    }
}

fn into_domain_value(
    attribute_id: AttributeId,
    result: Result<ValidatedAttributeValue, AttributeValueRejection>,
) -> Result<ProductAttributeValue, ProductAttributeValueValidationError> {
    match result {
        Ok(ValidatedAttributeValue::OptionValue(option_id)) => {
            Ok(ProductAttributeValue::with_option(attribute_id, option_id))
        }
        Ok(ValidatedAttributeValue::FreeValue(value)) => {
            Ok(ProductAttributeValue::with_value(attribute_id, value)?)
        }
        Err(rejection) => Err(rejection.into()),
    }
}

pub(crate) async fn build_product_attribute_value(
    catalog: &dyn AttributeCatalog,
    attribute_id: AttributeId,
    option_id: Option<AttributeOptionId>,
    value: Option<String>,
    allowed_attribute_ids: &HashSet<AttributeId>,
) -> Result<ProductAttributeValue, ProductAttributeValueValidationError> {
    if !allowed_attribute_ids.contains(&attribute_id) {
        return Err(
            ProductAttributeValueValidationError::AttributeNotAllowedForProductType,
        );
    }

    let candidate = into_candidate(option_id, value)?;
    let result = catalog
        .validate_attribute_value(attribute_id, candidate)
        .await
        .map_err(|error| match error {
            AttributeCatalogError::Rejected(rejection) => rejection.into(),
            other => ProductAttributeValueValidationError::Unexpected(other),
        })?;
    into_domain_value(attribute_id, Ok(result))
}

pub(crate) async fn build_product_attribute_values(
    catalog: &dyn AttributeCatalog,
    inputs: Vec<ProductAttributeValueInput>,
    allowed_attribute_ids: &HashSet<AttributeId>,
) -> Result<Vec<ProductAttributeValue>, ProductAttributeValueValidationError> {
    if inputs.is_empty() {
        return Ok(Vec::new());
    }

    let mut seen_attribute_ids = HashSet::new();
    for input in &inputs {
        if !allowed_attribute_ids.contains(&input.attribute_id) {
            return Err(
                ProductAttributeValueValidationError::AttributeNotAllowedForProductType,
            );
        }
        if !seen_attribute_ids.insert(input.attribute_id) {
            return Err(ProductError::DuplicateAttributeValue.into());
        }
    }

    let candidates = inputs
        .iter()
        .map(|input| {
            Ok((
                input.attribute_id,
                into_candidate(input.option_id, input.value.clone())?,
            ))
        })
        .collect::<Result<Vec<_>, ProductAttributeValueValidationError>>()?;

    let results = catalog
        .validate_attribute_values(candidates)
        .await
        .map_err(ProductAttributeValueValidationError::Unexpected)?;

    if results.len() != inputs.len() {
        return Err(ProductAttributeValueValidationError::Unexpected(
            AttributeCatalogError::InvalidResponse,
        ));
    }

    inputs
        .into_iter()
        .zip(results)
        .map(|(input, result)| into_domain_value(input.attribute_id, result))
        .collect()
}
