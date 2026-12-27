use serde::Serialize;
use uuid::Uuid;

use crate::features::product_type::application::read_models::ProductTypeAttributeDetails;

/// One attribute attached to a product type, with the display data
/// resolved from the attribute feature.
#[derive(Debug, Serialize)]
pub struct ProductTypeAttributeResponse {
    pub attribute_id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub is_required: bool,
    pub is_variant_axis: bool,
}

impl From<ProductTypeAttributeDetails> for ProductTypeAttributeResponse {
    fn from(details: ProductTypeAttributeDetails) -> Self {
        Self {
            attribute_id: details.attribute_id.value(),
            code: details.code,
            title_fa: details.title_fa,
            title_en: details.title_en,
            data_type: details.data_type,
            unit: details.unit,
            is_required: details.is_required,
            is_variant_axis: details.is_variant_axis,
        }
    }
}
