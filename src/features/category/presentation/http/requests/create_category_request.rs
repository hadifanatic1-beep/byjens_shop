use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    features::category::{
        application::CreateCategoryCommand,
        domain::CategoryId,
        presentation::requests::request_validations::{
            validate_category_description, validate_category_slug, validate_category_title_en,
            validate_category_title_fa,
        },
    },
    shared::{
        http::fields::{NullableField, RequiredField},
        kernel::ProductTypeId,
    },
};

impl From<CreateCategoryRequest> for CreateCategoryCommand {
    fn from(request: CreateCategoryRequest) -> Self {
        let description = request.description.into_option();
        let product_type_id = request.product_type_id.map(ProductTypeId::from_uuid);
        let parent_id = request.parent_id.into_option().map(CategoryId::from_uuid);

        Self {
            title_fa: request.title_fa,
            title_en: request.title_en,
            slug: request.slug,
            description,
            parent_id,
            product_type_id,
        }
    }
}

// --------------------------------------------------
// Request
// --------------------------------------------------

#[derive(Debug, Deserialize, Validate)]
pub struct CreateCategoryRequest {
    #[garde(custom(validate_category_title_fa))]
    pub title_fa: String,

    #[garde(custom(validate_category_title_en))]
    pub title_en: String,

    #[garde(custom(validate_category_slug))]
    pub slug: String,

    #[serde(default)]
    #[garde(custom(validate_category_description))]
    pub description: NullableField<String>,

    #[serde(deserialize_with = "RequiredField::deserialize")]
    #[garde(skip)]
    pub parent_id: RequiredField<Uuid>,

    #[serde(default)]
    #[garde(skip)]
    pub product_type_id: Option<Uuid>,
}

// --------------------------------------------------
// Tests
// --------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // --------------------------------------------------
    // Test helpers
    // --------------------------------------------------

    fn valid_request() -> CreateCategoryRequest {
        CreateCategoryRequest {
            title_fa: "الکترونیک".to_string(),
            title_en: "Electronics".to_string(),
            slug: "electronics".to_string(),
            description: NullableField::Missing,
            parent_id: RequiredField::Null,
            product_type_id: None,
        }
    }

    fn valid_json() -> &'static str {
        r#"
        {
            "title_fa": "الکترونیک",
            "title_en": "Electronics",
            "slug": "electronics",
            "description": "Electronic products",
            "parent_id": null
        }
        "#
    }

    // --------------------------------------------------
    // Deserialization tests
    // --------------------------------------------------

    mod deserialization {
        use super::*;

        // ----------------------------------------------
        // General request
        // ----------------------------------------------

        #[test]
        fn should_deserialize_valid_request() {
            let request: CreateCategoryRequest = serde_json::from_str(valid_json()).unwrap();

            assert!(request.validate().is_ok());
        }

        // ----------------------------------------------
        // Description
        // ----------------------------------------------

        #[test]
        fn should_deserialize_missing_description_as_missing() {
            let json = r#"
            {
                "title_fa": "الکترونیک",
                "title_en": "Electronics",
                "slug": "electronics",
                "parent_id": null
            }
            "#;

            let request: CreateCategoryRequest = serde_json::from_str(json).unwrap();

            assert!(matches!(request.description, NullableField::Missing));
        }

        #[test]
        fn should_reject_invalid_parent_id() {
            let json = r#"
            {
                "title_fa": "الکترونیک",
                "title_en": "Electronics",
                "slug": "electronics",
                "parent_id": "not-a-uuid"
            }
            "#;

            assert!(serde_json::from_str::<CreateCategoryRequest>(json).is_err());
        }

        #[test]
        fn should_deserialize_null_description_as_null() {
            let json = r#"
            {
                "title_fa": "الکترونیک",
                "title_en": "Electronics",
                "slug": "electronics",
                "description": null,
                "parent_id": null
            }
            "#;

            let request: CreateCategoryRequest = serde_json::from_str(json).unwrap();

            assert!(matches!(request.description, NullableField::Null));
        }

        #[test]
        fn should_deserialize_description_value() {
            let request: CreateCategoryRequest = serde_json::from_str(valid_json()).unwrap();

            assert!(matches!(
                request.description,
                NullableField::Value(value)
                    if value == "Electronic products"
            ));
        }

        // ----------------------------------------------
        // Parent ID
        // ----------------------------------------------

        #[test]
        fn should_reject_missing_parent_id() {
            let json = r#"
            {
                "title_fa": "الکترونیک",
                "title_en": "Electronics",
                "slug": "electronics"
            }
            "#;

            assert!(serde_json::from_str::<CreateCategoryRequest>(json).is_err());
        }

        #[test]
        fn should_deserialize_null_parent_id() {
            let json = r#"
            {
                "title_fa": "الکترونیک",
                "title_en": "Electronics",
                "slug": "electronics",
                "parent_id": null
            }
            "#;

            let request: CreateCategoryRequest = serde_json::from_str(json).unwrap();

            assert!(matches!(request.parent_id, RequiredField::Null));
        }

        #[test]
        fn should_deserialize_parent_id_value() {
            let parent_id = Uuid::new_v4();

            let json = format!(
                r#"{{
                    "title_fa": "الکترونیک",
                    "title_en": "Electronics",
                    "slug": "electronics",
                    "parent_id": "{parent_id}"
                }}"#
            );

            let request: CreateCategoryRequest = serde_json::from_str(&json).unwrap();

            assert!(matches!(
                request.parent_id,
                RequiredField::Value(value) if value == parent_id
            ));
        }
    }

    // --------------------------------------------------
    // Validation tests
    // --------------------------------------------------

    mod validation {
        use super::*;

        // ----------------------------------------------
        // Valid requests
        // ----------------------------------------------

        #[test]
        fn should_accept_valid_request() {
            let request = CreateCategoryRequest {
                description: NullableField::Value("Electronic products".to_string()),
                ..valid_request()
            };

            assert!(request.validate().is_ok());
        }

        #[test]
        fn should_accept_request_without_description() {
            let request = valid_request();

            assert!(request.validate().is_ok());
        }

        // ----------------------------------------------
        // Title FA
        // ----------------------------------------------

        #[test]
        fn should_reject_empty_title_fa() {
            let request = CreateCategoryRequest {
                title_fa: String::new(),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        #[test]
        fn should_reject_title_fa_exceeding_max_length() {
            let request = CreateCategoryRequest {
                title_fa: "ا".repeat(101),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        #[test]
        fn should_reject_title_fa_containing_only_whitespace() {
            let request = CreateCategoryRequest {
                title_fa: "   ".to_string(),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        // ----------------------------------------------
        // Title EN
        // ----------------------------------------------

        #[test]
        fn should_reject_empty_title_en() {
            let request = CreateCategoryRequest {
                title_en: String::new(),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        #[test]
        fn should_reject_title_en_exceeding_max_length() {
            let request = CreateCategoryRequest {
                title_en: "a".repeat(101),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        #[test]
        fn should_reject_title_en_containing_only_whitespace() {
            let request = CreateCategoryRequest {
                title_en: "   ".to_string(),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        // ----------------------------------------------
        // Slug
        // ----------------------------------------------

        #[test]
        fn should_reject_empty_slug() {
            let request = CreateCategoryRequest {
                slug: String::new(),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        #[test]
        fn should_reject_slug_exceeding_max_length() {
            let request = CreateCategoryRequest {
                slug: "a".repeat(121),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        #[test]
        fn should_reject_slug_with_uppercase_letters() {
            let request = CreateCategoryRequest {
                slug: "Electronics".to_string(),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        #[test]
        fn should_reject_slug_with_consecutive_hyphens() {
            let request = CreateCategoryRequest {
                slug: "mobile--phones".to_string(),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }

        // ----------------------------------------------
        // Description
        // ----------------------------------------------

        #[test]
        fn should_reject_description_exceeding_max_length() {
            let request = CreateCategoryRequest {
                description: NullableField::Value("a".repeat(2001)),
                ..valid_request()
            };

            assert!(request.validate().is_err());
        }
    }
}
