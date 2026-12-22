use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    features::product::{
        application::UpdateProductDetailsCommand,
        domain::ProductId,
        presentation::requests::request_validations::{
            validate_product_description, validate_product_slug, validate_product_title_en,
            validate_product_title_fa,
        },
    },
    shared::{
        application::patch::FieldPatch,
        http::request::fields::{NullableField, OptionalField},
    },
};

impl From<(Uuid, UpdateProductDetailsRequest)> for UpdateProductDetailsCommand {
    fn from((id, request): (Uuid, UpdateProductDetailsRequest)) -> Self {
        let title_fa = match request.title_fa {
            OptionalField::Missing => None,
            OptionalField::Value(value) => Some(value),
        };

        let title_en = match request.title_en {
            OptionalField::Missing => None,
            OptionalField::Value(value) => Some(value),
        };

        let slug = match request.slug {
            OptionalField::Missing => None,
            OptionalField::Value(value) => Some(value),
        };

        let description = match request.description {
            NullableField::Missing => FieldPatch::Unchanged,
            NullableField::Null => FieldPatch::Clear,
            NullableField::Value(value) => FieldPatch::Set(value),
        };

        Self {
            id: ProductId::from_uuid(id),
            title_fa,
            title_en,
            slug,
            description,
        }
    }
}

#[derive(Debug, Deserialize, Default, Validate)]
#[serde(default)]
pub struct UpdateProductDetailsRequest {
    #[garde(custom(validate_product_title_fa))]
    pub title_fa: OptionalField<String>,

    #[garde(custom(validate_product_title_en))]
    pub title_en: OptionalField<String>,

    #[garde(custom(validate_product_slug))]
    pub slug: OptionalField<String>,

    #[garde(custom(validate_product_description))]
    pub description: NullableField<String>,
}
