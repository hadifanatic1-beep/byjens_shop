use crate::features::attribute::domain::{AttributeId, AttributeOptionId};

/// A not-yet-validated attribute value as supplied by the caller.
///
/// Exactly one of `option_id` / `value` must be set. The input is turned
/// into a domain `ProductAttributeValue` by the attribute value validation
/// shared by the create / set use cases, which checks the referenced
/// attribute (and option) against the `attribute` feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductAttributeValueInput {
    pub attribute_id: AttributeId,
    pub option_id: Option<AttributeOptionId>,
    pub value: Option<String>,
}

impl ProductAttributeValueInput {
    pub fn with_option(attribute_id: AttributeId, option_id: AttributeOptionId) -> Self {
        Self {
            attribute_id,
            option_id: Some(option_id),
            value: None,
        }
    }

    pub fn with_value(attribute_id: AttributeId, value: impl Into<String>) -> Self {
        Self {
            attribute_id,
            option_id: None,
            value: Some(value.into()),
        }
    }
}
