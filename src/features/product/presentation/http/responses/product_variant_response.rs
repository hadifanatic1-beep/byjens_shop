use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::features::product::application::{
    ProductVariantDetails, ProductVariantOptionDetails, VariantAttributeDetails,
    VariantOptionDetails,
};

/// The variant-axis attribute one option selection belongs to,
/// with its display details.
#[derive(Debug, Serialize)]
pub struct ProductVariantAttributeResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
}

impl From<&VariantAttributeDetails> for ProductVariantAttributeResponse {
    fn from(details: &VariantAttributeDetails) -> Self {
        Self {
            id: details.id.value(),
            code: details.code.clone(),
            title_fa: details.title_fa.clone(),
            title_en: details.title_en.clone(),
            data_type: details.data_type.clone(),
            unit: details.unit.clone(),
        }
    }
}

/// The attribute option one variant axis selection picks, with
/// its display details.
#[derive(Debug, Serialize)]
pub struct ProductVariantOptionValueResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

impl From<&VariantOptionDetails> for ProductVariantOptionValueResponse {
    fn from(details: &VariantOptionDetails) -> Self {
        Self {
            id: details.id.value(),
            code: details.code.clone(),
            title_fa: details.title_fa.clone(),
            title_en: details.title_en.clone(),
        }
    }
}

/// One axis selection of a variant: the selecting ids (the
/// combination's identity, kept for admin clients) plus nested
/// attribute and option details. The nested objects are `null`
/// only when the referenced row no longer exists.
#[derive(Debug, Serialize)]
pub struct ProductVariantOptionResponse {
    pub attribute_id: Uuid,
    pub option_id: Uuid,
    pub attribute: Option<ProductVariantAttributeResponse>,
    pub option: Option<ProductVariantOptionValueResponse>,
}

impl From<&ProductVariantOptionDetails> for ProductVariantOptionResponse {
    fn from(option: &ProductVariantOptionDetails) -> Self {
        Self {
            attribute_id: option.attribute_id.value(),
            option_id: option.option_id.value(),
            attribute: option.attribute.as_ref().map(Into::into),
            option: option.option.as_ref().map(Into::into),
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

impl From<ProductVariantDetails> for ProductVariantResponse {
    fn from(variant: ProductVariantDetails) -> Self {
        Self {
            id: variant.id.value(),
            product_id: variant.product_id.value(),
            sku: variant.sku,
            price_minor: variant.price_minor,
            stock_quantity: variant.stock_quantity,
            options: variant.options.iter().map(Into::into).collect(),
            created_at: variant.created_at,
            updated_at: variant.updated_at,
        }
    }
}
