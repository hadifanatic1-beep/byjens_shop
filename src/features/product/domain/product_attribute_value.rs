use crate::features::attribute::domain::value_objects::{AttributeId, AttributeOptionId};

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

        if value.trim().is_empty() {
            return Err(ProductError::EmptyAttributeValue);
        }

        Ok(Self {
            attribute_id,
            option_id: None,
            value: Some(value),
        })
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
