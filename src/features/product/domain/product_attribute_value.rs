use crate::{
    features::attribute::domain::value_objects::{AttributeId, AttributeOptionId},
    features::product::constraints::PRODUCT_ATTRIBUTE_VALUE_MAX_LENGTH,
};

use super::error::ProductError;

/// A single attribute assigned to a product, e.g. «رنگ = قرمز».
///
/// This entity lives in the `product` feature because it is part of the
/// Product aggregate: its lifecycle is tied to the product and `Product`
/// enforces the invariants (at most one value per attribute, non-empty
/// value). It only *references* the `attribute` feature through IDs,
/// so the dependency stays one-way: `product -> attribute`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductAttributeValue {
    attribute_id: AttributeId,
    option_id: Option<AttributeOptionId>,
    value: Option<String>,
}

impl ProductAttributeValue {
    /// Creates a value backed by an `AttributeOption` (select-like attribute).
    pub fn with_option(attribute_id: AttributeId, option_id: AttributeOptionId) -> Self {
        Self {
            attribute_id,
            option_id: Some(option_id),
            value: None,
        }
    }

    /// Creates a free-form value (text / number / ...).
    pub fn with_value(
        attribute_id: AttributeId,
        value: impl Into<String>,
    ) -> Result<Self, ProductError> {
        let value = value.into();
        let value = value.trim().to_owned();

        if value.is_empty() {
            return Err(ProductError::EmptyAttributeValue);
        }

        if value.chars().count() > PRODUCT_ATTRIBUTE_VALUE_MAX_LENGTH {
            return Err(ProductError::AttributeValueTooLong {
                max: PRODUCT_ATTRIBUTE_VALUE_MAX_LENGTH,
            });
        }

        Ok(Self {
            attribute_id,
            option_id: None,
            value: Some(value),
        })
    }

    /// Reconstitutes a value from persisted data.
    ///
    /// Unlike the other constructors the input comes from storage, so the
    /// "exactly one of option / free-form value" invariant is re-checked
    /// here instead of being guaranteed by construction.
    pub fn reconstitute(
        attribute_id: AttributeId,
        option_id: Option<AttributeOptionId>,
        value: Option<String>,
    ) -> Result<Self, ProductError> {
        match (option_id, value) {
            (Some(option_id), None) => Ok(Self::with_option(attribute_id, option_id)),
            (None, Some(value)) => Self::with_value(attribute_id, value),
            _ => Err(ProductError::InvalidAttributeValue),
        }
    }

    pub fn attribute_id(&self) -> AttributeId {
        self.attribute_id
    }

    pub fn option_id(&self) -> Option<AttributeOptionId> {
        self.option_id
    }

    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
}
