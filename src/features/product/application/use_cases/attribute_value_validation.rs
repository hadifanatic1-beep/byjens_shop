use std::collections::HashSet;

use thiserror::Error;

use crate::features::{
    attribute::domain::{AttributeId, AttributeOptionId},
    product::{
        application::{
            dtos::ProductAttributeValueInput,
            ports::{AttributeCatalog, AttributeCatalogError, AttributeValueKind},
        },
        domain::{ProductAttributeValue, ProductError},
    },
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

/// Validates a single attribute value input against the snapshot returned
/// by the product-defined `AttributeCatalog` port and builds the domain
/// value. Product never touches the attribute aggregate itself.
///
/// Rules, in order:
/// - exactly one of `option_id` / `value` must be present;
/// - the attribute must exist and be active;
/// - an option value requires an options-based attribute and an existing,
///   active option of that attribute;
/// - a free-form value requires a non-option attribute and must match its
///   kind (`number` must parse as a finite number, `boolean` must be
///   `true`/`false`; both are stored in normalized form).
pub(crate) async fn build_product_attribute_value(
    attribute_catalog: &dyn AttributeCatalog,
    attribute_id: AttributeId,
    option_id: Option<AttributeOptionId>,
    value: Option<String>,
) -> Result<ProductAttributeValue, ProductAttributeValueValidationError> {
    if option_id.is_some() == value.is_some() {
        return Err(ProductAttributeValueValidationError::InvalidValue);
    }

    let attribute = attribute_catalog
        .find_attribute(attribute_id)
        .await
        .map_err(ProductAttributeValueValidationError::Unexpected)?
        .ok_or(ProductAttributeValueValidationError::AttributeNotFound)?;

    if !attribute.is_active {
        return Err(ProductAttributeValueValidationError::AttributeNotActive);
    }

    if let Some(option_id) = option_id {
        if attribute.kind != AttributeValueKind::Options {
            return Err(ProductAttributeValueValidationError::OptionsNotSupported);
        }

        let option = attribute
            .options
            .iter()
            .find(|option| option.option_id == option_id)
            .ok_or(ProductAttributeValueValidationError::AttributeOptionNotFound)?;

        if !option.is_active {
            return Err(ProductAttributeValueValidationError::AttributeOptionNotActive);
        }

        return Ok(ProductAttributeValue::with_option(attribute_id, option_id));
    }

    let value = value.expect("exactly one of option_id / value is set");

    if attribute.kind == AttributeValueKind::Options {
        return Err(ProductAttributeValueValidationError::OptionRequired);
    }

    let value = match attribute.kind {
        AttributeValueKind::Number => {
            let parsed: f64 = value
                .trim()
                .parse()
                .map_err(|_| ProductAttributeValueValidationError::InvalidValue)?;

            if !parsed.is_finite() {
                return Err(ProductAttributeValueValidationError::InvalidValue);
            }

            value
        }
        AttributeValueKind::Boolean => {
            let parsed: bool = value
                .trim()
                .to_ascii_lowercase()
                .parse()
                .map_err(|_| ProductAttributeValueValidationError::InvalidValue)?;

            parsed.to_string()
        }
        _ => value,
    };

    Ok(ProductAttributeValue::with_value(attribute_id, value)?)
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
