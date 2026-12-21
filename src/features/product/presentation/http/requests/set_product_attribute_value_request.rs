use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

use crate::features::product::presentation::requests::request_validations::validate_optional_product_attribute_value;

/// Body of `PUT /products/{id}/attributes/{attribute_id}`.
///
/// Exactly one of `option_id` / `value` must be provided. The request
/// validation only checks the free-form value itself; the "exactly one"
/// rule (and everything that needs the attribute aggregate) is enforced
/// by the set-attribute-value use case.
#[derive(Debug, Deserialize, Validate)]
pub struct SetProductAttributeValueRequest {
    #[serde(default)]
    #[garde(skip)]
    pub option_id: Option<Uuid>,

    #[serde(default)]
    #[garde(custom(validate_optional_product_attribute_value))]
    pub value: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_request() -> SetProductAttributeValueRequest {
        SetProductAttributeValueRequest {
            option_id: None,
            value: Some("18 months warranty".to_owned()),
        }
    }

    #[test]
    fn should_accept_valid_free_value() {
        assert!(valid_request().validate().is_ok());
    }

    #[test]
    fn should_accept_option_id() {
        let request = SetProductAttributeValueRequest {
            option_id: Some(Uuid::new_v4()),
            value: None,
        };

        assert!(request.validate().is_ok());
    }

    #[test]
    fn should_reject_empty_value() {
        let request = SetProductAttributeValueRequest {
            option_id: None,
            value: Some("   ".to_owned()),
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_value_exceeding_max_length() {
        let request = SetProductAttributeValueRequest {
            option_id: None,
            value: Some("a".repeat(1001)),
        };

        assert!(request.validate().is_err());
    }
}
