use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    features::product::{
        application::{CreateProductCommand, ProductAttributeValueInput, ProductImageInput},
        constraints::PRODUCT_DEFAULT_CURRENCY,
        presentation::requests::{
            ProductAttributeValueRequest, ProductImageRequest,
            request_validations::{
                validate_product_attribute_values, validate_product_currency,
                validate_product_description, validate_product_images,
                validate_product_price_minor, validate_product_slug,
                validate_product_stock_quantity, validate_product_title_en,
                validate_product_title_fa,
            },
        },
    },
    shared::{
        http::fields::NullableField,
        kernel::{CategoryId, ProductTypeId},
    },
};

fn default_currency() -> String {
    PRODUCT_DEFAULT_CURRENCY.to_owned()
}

impl From<CreateProductRequest> for CreateProductCommand {
    fn from(request: CreateProductRequest) -> Self {
        let description = request.description.into_option();

        Self {
            title_fa: request.title_fa,
            title_en: request.title_en,
            slug: request.slug,
            description,
            product_type_id: ProductTypeId::from_uuid(request.product_type_id),
            category_ids: request
                .category_ids
                .into_iter()
                .map(CategoryId::from_uuid)
                .collect(),
            price_minor: request.price_minor,
            currency: request.currency,
            stock_quantity: request.stock_quantity,
            images: request
                .images
                .into_iter()
                .map(|image| ProductImageInput {
                    url: image.url,
                    alt_text: image.alt_text,
                })
                .collect(),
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

    #[garde(skip)]
    pub product_type_id: Uuid,

    #[serde(default)]
    #[garde(custom(validate_product_attribute_values))]
    pub attribute_values: Vec<ProductAttributeValueRequest>,

    #[serde(default)]
    #[garde(skip)]
    pub category_ids: Vec<Uuid>,

    #[serde(default)]
    #[garde(custom(validate_product_price_minor))]
    pub price_minor: i64,

    #[serde(default = "default_currency")]
    #[garde(custom(validate_product_currency))]
    pub currency: String,

    #[serde(default)]
    #[garde(custom(validate_product_stock_quantity))]
    pub stock_quantity: i64,

    #[serde(default)]
    #[garde(custom(validate_product_images))]
    pub images: Vec<ProductImageRequest>,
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
            product_type_id: Uuid::new_v4(),
            attribute_values: Vec::new(),
            category_ids: Vec::new(),
            price_minor: 0,
            currency: default_currency(),
            stock_quantity: 0,
            images: Vec::new(),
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
