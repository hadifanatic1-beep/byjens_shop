use garde::Validate;
use serde::Deserialize;

use crate::{
    features::product::{
        application::{CreateProductCommand, ProductAttributeValueInput},
        presentation::requests::{
            ProductAttributeValueRequest,
            request_validations::{
                validate_product_attribute_values, validate_product_description,
                validate_product_slug, validate_product_title_en, validate_product_title_fa,
            },
        },
    },
    shared::http::request::fields::NullableField,
};

impl From<CreateProductRequest> for CreateProductCommand {
    fn from(request: CreateProductRequest) -> Self {
        let description = match request.description {
            NullableField::Missing | NullableField::Null => None,
            NullableField::Value(value) => Some(value),
        };

        Self {
            title_fa: request.title_fa,
            title_en: request.title_en,
            slug: request.slug,
            description,
            attribute_values: request
                .attribute_values
                .into_iter()
                .map(ProductAttributeValueInput::from)
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize, Validate)]
pub struct CreateProductRequest {
    #[garde(custom(validate_product_title_fa))]
    pub title_fa: String,

    #[garde(custom(validate_product_title_en))]
    pub title_en: String,

    #[garde(custom(validate_product_slug))]
    pub slug: String,

    #[serde(default)]
    #[garde(custom(validate_product_description))]
    pub description: NullableField<String>,

    #[serde(default)]
    #[garde(custom(validate_product_attribute_values))]
    pub attribute_values: Vec<ProductAttributeValueRequest>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_request() -> CreateProductRequest {
        CreateProductRequest {
            title_fa: "گوشی هوشمند".to_string(),
            title_en: "Smartphone".to_string(),
            slug: "smartphone".to_string(),
            description: NullableField::Missing,
            attribute_values: Vec::new(),
        }
    }

    #[test]
    fn should_accept_valid_request() {
        assert!(valid_request().validate().is_ok());
    }

    #[test]
    fn should_reject_empty_title_fa() {
        let request = CreateProductRequest {
            title_fa: String::new(),
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_title_en_exceeding_max_length() {
        let request = CreateProductRequest {
            title_en: "a".repeat(101),
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_slug_with_uppercase_letters() {
        let request = CreateProductRequest {
            slug: "Smartphone".to_string(),
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_slug_with_consecutive_hyphens() {
        let request = CreateProductRequest {
            slug: "smart--phones".to_string(),
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_description_exceeding_max_length() {
        let request = CreateProductRequest {
            description: NullableField::Value("a".repeat(2001)),
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_accept_valid_attribute_values() {
        let request = CreateProductRequest {
            attribute_values: vec![
                ProductAttributeValueRequest {
                    attribute_id: uuid::Uuid::new_v4(),
                    option_id: Some(uuid::Uuid::new_v4()),
                    value: None,
                },
                ProductAttributeValueRequest {
                    attribute_id: uuid::Uuid::new_v4(),
                    option_id: None,
                    value: Some("18 months warranty".to_string()),
                },
            ],
            ..valid_request()
        };

        assert!(request.validate().is_ok());
    }

    #[test]
    fn should_reject_attribute_value_with_both_option_and_value() {
        let request = CreateProductRequest {
            attribute_values: vec![ProductAttributeValueRequest {
                attribute_id: uuid::Uuid::new_v4(),
                option_id: Some(uuid::Uuid::new_v4()),
                value: Some("red".to_string()),
            }],
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_attribute_value_with_neither_option_nor_value() {
        let request = CreateProductRequest {
            attribute_values: vec![ProductAttributeValueRequest {
                attribute_id: uuid::Uuid::new_v4(),
                option_id: None,
                value: None,
            }],
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_duplicate_attribute_values() {
        let attribute_id = uuid::Uuid::new_v4();

        let request = CreateProductRequest {
            attribute_values: vec![
                ProductAttributeValueRequest {
                    attribute_id,
                    option_id: None,
                    value: Some("one".to_string()),
                },
                ProductAttributeValueRequest {
                    attribute_id,
                    option_id: None,
                    value: Some("two".to_string()),
                },
            ],
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_empty_attribute_value() {
        let request = CreateProductRequest {
            attribute_values: vec![ProductAttributeValueRequest {
                attribute_id: uuid::Uuid::new_v4(),
                option_id: None,
                value: Some("   ".to_string()),
            }],
            ..valid_request()
        };

        assert!(request.validate().is_err());
    }
}
