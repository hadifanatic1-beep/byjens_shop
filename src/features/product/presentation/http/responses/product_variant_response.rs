use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::features::product::domain::{ProductVariant, VariantAttributeOption};

/// One axis selection of a variant. Presented by ids: variants are
/// an admin-facing representation where ids are the stable handle
/// (the combination key itself is never exposed).
#[derive(Debug, Serialize)]
pub struct ProductVariantOptionResponse {
    pub attribute_id: Uuid,
    pub option_id: Uuid,
}

impl From<VariantAttributeOption> for ProductVariantOptionResponse {
    fn from(option: VariantAttributeOption) -> Self {
        Self {
            attribute_id: option.attribute_id.value(),
            option_id: option.option_id.value(),
        }
    }
}

/// A sellable variant of a product. Currency is product-level and
/// shared, so it is not repeated here.
#[derive(Debug, Serialize)]
pub struct ProductVariantResponse {
    pub id: Uuid,
    pub product_id: Uuid,
    pub sku: Option<String>,
    pub price_minor: i64,
    pub stock_quantity: i64,
    pub options: Vec<ProductVariantOptionResponse>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ProductVariant> for ProductVariantResponse {
    fn from(variant: ProductVariant) -> Self {
        Self {
            id: variant.id().value(),
            product_id: variant.product_id().value(),
            sku: variant.sku().map(str::to_owned),
            price_minor: variant.price_minor(),
            stock_quantity: variant.stock_quantity(),
            options: variant
                .combination()
                .to_vec()
                .into_iter()
                .map(Into::into)
                .collect(),
            created_at: variant.created_at(),
            updated_at: variant.updated_at(),
        }
    }
}
