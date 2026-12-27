use serde::Serialize;
use uuid::Uuid;

use crate::features::category::application::{
    CategoryAttributeDetails, CategoryAttributeOptionDetails,
};

/// One attribute option of a category filter attribute. The `id` is
/// exposed because clients need it to filter products by option.
#[derive(Debug, Serialize)]
pub struct CategoryAttributeOptionResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

impl From<CategoryAttributeOptionDetails> for CategoryAttributeOptionResponse {
    fn from(option: CategoryAttributeOptionDetails) -> Self {
        Self {
            id: option.id.value(),
            code: option.code,
            title_fa: option.title_fa,
            title_en: option.title_en,
        }
    }
}

/// One filterable attribute of a category: an attribute linked to
/// the category's product type, with its options for select-type
/// attributes (empty for the other data types).
#[derive(Debug, Serialize)]
pub struct CategoryAttributeResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub options: Vec<CategoryAttributeOptionResponse>,
}

impl From<CategoryAttributeDetails> for CategoryAttributeResponse {
    fn from(attribute: CategoryAttributeDetails) -> Self {
        Self {
            id: attribute.attribute_id.value(),
            code: attribute.code,
            title_fa: attribute.title_fa,
            title_en: attribute.title_en,
            data_type: attribute.data_type,
            unit: attribute.unit,
            options: attribute
                .options
                .into_iter()
                .map(CategoryAttributeOptionResponse::from)
                .collect(),
        }
    }
}
