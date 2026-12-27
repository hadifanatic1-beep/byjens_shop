use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    features::product::{
        application::{ProductImageInput, UpdateProductDetailsCommand},
        domain::ProductId,
        presentation::requests::{
            ProductImageRequest,
            request_validations::{
                validate_product_currency, validate_product_description, validate_product_images,
                validate_product_price_minor, validate_product_slug,
                validate_product_stock_quantity, validate_product_title_en,
                validate_product_title_fa,
            },
        },
    },
    shared::{
        http::fields::{NullableField, OptionalField},
        kernel::CategoryId,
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
            categories: match request.categories {
                OptionalField::Missing => FieldPatch::Unchanged,
                OptionalField::Value(ids) => {
                    FieldPatch::Set(ids.into_iter().map(CategoryId::from_uuid).collect())
                }
            },
            price_minor: request.price_minor.into_option(),
            currency: request.currency.into_option(),
            stock_quantity: request.stock_quantity.into_option(),
            images: request.images.into_option().map(|images| {
                images
                    .into_iter()
                    .map(|image| ProductImageInput {
                        url: image.url,
                        alt_text: image.alt_text,
                    })
                    .collect()
            }),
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

    /// Category memberships to replace with. Omitted = unchanged;
    /// an empty list clears all memberships. Membership is exact:
    /// no parent/child inheritance.
    #[garde(skip)]
    pub categories: OptionalField<Vec<Uuid>>,

    #[garde(custom(validate_product_price_minor))]
    pub price_minor: OptionalField<i64>,

    #[garde(custom(validate_product_currency))]
    pub currency: OptionalField<String>,

    #[garde(custom(validate_product_stock_quantity))]
    pub stock_quantity: OptionalField<i64>,

    #[garde(custom(validate_product_images))]
    pub images: OptionalField<Vec<ProductImageRequest>>,
}
