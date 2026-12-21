use garde::Validate;
use serde::Deserialize;

use crate::{
    features::product::{
        application::CreateProductCommand,
        presentation::requests::request_validations::{
            validate_product_description, validate_product_slug, validate_product_title_en,
            validate_product_title_fa,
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
}
