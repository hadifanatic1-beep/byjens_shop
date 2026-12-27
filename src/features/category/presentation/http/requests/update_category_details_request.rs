use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    features::category::{
        application::UpdateCategoryDetailsCommand,
        domain::CategoryId,
        presentation::requests::request_validations::{
            validate_category_description, validate_category_slug, validate_category_title_en,
            validate_category_title_fa,
        },
    },
    shared::{
        http::fields::{NullableField, OptionalField},
        kernel::ProductTypeId,
        patch::FieldPatch,
    },
};

impl From<(Uuid, UpdateCategoryDetailsRequest)> for UpdateCategoryDetailsCommand {
    fn from((id, request): (Uuid, UpdateCategoryDetailsRequest)) -> Self {
        let product_type_id = match request.product_type_id {
            NullableField::Missing => FieldPatch::Unchanged,
            NullableField::Null => FieldPatch::Clear,
            NullableField::Value(id) => FieldPatch::Set(ProductTypeId::from_uuid(id)),
        };

        Self {
            id: CategoryId::from_uuid(id),
            title_fa: request.title_fa.into_option(),
            title_en: request.title_en.into_option(),
            slug: request.slug.into_option(),
            description: FieldPatch::from(request.description),
            product_type_id,
        }
    }
}

#[derive(Debug, Deserialize, Default, Validate)]
#[serde(default)]
pub struct UpdateCategoryDetailsRequest {
    #[garde(custom(validate_category_title_fa))]
    pub title_fa: OptionalField<String>,

    #[garde(custom(validate_category_title_en))]
    pub title_en: OptionalField<String>,

    #[garde(custom(validate_category_slug))]
    pub slug: OptionalField<String>,

    #[garde(custom(validate_category_description))]
    pub description: NullableField<String>,

    #[garde(skip)]
    pub product_type_id: NullableField<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // --------------------------------------------------
    // Deserialize tests
    // --------------------------------------------------

    #[test]
    fn should_deserialize_missing_description_as_missing() {
        let json = r#"
        {
            "title_fa": "الکترونیک",
            "title_en": "Electronics",
            "slug": "electronics"
        }
        "#;

        let request: UpdateCategoryDetailsRequest = serde_json::from_str(json).unwrap();

        assert!(matches!(request.description, NullableField::Missing));
    }

    #[test]
    fn should_deserialize_null_description_as_null() {
        let json = r#"
        {
            "title_fa": "الکترونیک",
            "title_en": "Electronics",
            "slug": "electronics",
            "description": null
        }
        "#;

        let request: UpdateCategoryDetailsRequest = serde_json::from_str(json).unwrap();

        assert!(matches!(request.description, NullableField::Null));
    }

    #[test]
    fn should_deserialize_description_value() {
        let json = r#"
        {
            "title_fa": "الکترونیک",
            "title_en": "Electronics",
            "slug": "electronics",
            "description": "Electronic products"
        }
        "#;

        let request: UpdateCategoryDetailsRequest = serde_json::from_str(json).unwrap();

        assert!(matches!(
            request.description,
            NullableField::Value(value)
                if value == "Electronic products"
        ));
    }

    #[test]
    fn should_deserialize_optional_title_fields() {
        let json = r#"
        {
            "title_fa": "موبایل"
        }
        "#;

        let request: UpdateCategoryDetailsRequest = serde_json::from_str(json).unwrap();

        assert!(matches!(
            request.title_fa,
            OptionalField::Value(value) if value == "موبایل"
        ));
        assert!(matches!(request.title_en, OptionalField::Missing));
        assert!(matches!(request.slug, OptionalField::Missing));
        assert!(matches!(request.description, NullableField::Missing));
    }

    // --------------------------------------------------
    // Validation tests
    // --------------------------------------------------

    #[test]
    fn should_accept_valid_request() {
        let request = UpdateCategoryDetailsRequest {
            title_fa: OptionalField::Value("الکترونیک".to_string()),
            title_en: OptionalField::Value("Electronics".to_string()),
            slug: OptionalField::Value("electronics".to_string()),
            description: NullableField::Value("Electronic products".to_string()),
            product_type_id: NullableField::Missing,
        };

        assert!(request.validate().is_ok());
    }

    #[test]
    fn should_accept_request_with_all_fields_missing() {
        let request = UpdateCategoryDetailsRequest::default();

        assert!(request.validate().is_ok());
    }

    #[test]
    fn should_reject_empty_title_fa() {
        let request = UpdateCategoryDetailsRequest {
            title_fa: OptionalField::Value(String::new()),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_title_fa_exceeding_max_length() {
        let request = UpdateCategoryDetailsRequest {
            title_fa: OptionalField::Value("ا".repeat(101)),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_empty_title_en() {
        let request = UpdateCategoryDetailsRequest {
            title_en: OptionalField::Value(String::new()),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_title_en_exceeding_max_length() {
        let request = UpdateCategoryDetailsRequest {
            title_en: OptionalField::Value("a".repeat(101)),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_empty_slug() {
        let request = UpdateCategoryDetailsRequest {
            slug: OptionalField::Value(String::new()),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_slug_exceeding_max_length() {
        let request = UpdateCategoryDetailsRequest {
            slug: OptionalField::Value("a".repeat(121)),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_slug_with_uppercase_letters() {
        let request = UpdateCategoryDetailsRequest {
            slug: OptionalField::Value("Electronics".to_string()),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_slug_with_consecutive_hyphens() {
        let request = UpdateCategoryDetailsRequest {
            slug: OptionalField::Value("mobile--phones".to_string()),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_reject_description_exceeding_max_length() {
        let request = UpdateCategoryDetailsRequest {
            description: NullableField::Value("a".repeat(2001)),
            ..Default::default()
        };

        assert!(request.validate().is_err());
    }

    #[test]
    fn should_accept_null_description() {
        let request = UpdateCategoryDetailsRequest {
            description: NullableField::Null,
            ..Default::default()
        };

        assert!(request.validate().is_ok());
    }
}
