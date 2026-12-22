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
        http::fields::{NullableField, OptionalField},
        patch::FieldPatch,
    },
};

impl From<(Uuid, UpdateProductDetailsRequest)> for UpdateProductDetailsCommand {
    fn from((id, request): (Uuid, UpdateProductDetailsRequest)) -> Self {
        Self {
            id: ProductId::from_uuid(id),
            title_fa: request.title_fa.into_option(),
            title_en: request.title_en.into_option(),
            slug: request.slug.into_option(),
            description: FieldPatch::from(request.description),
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
