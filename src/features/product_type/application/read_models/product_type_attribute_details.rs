use crate::shared::kernel::AttributeId;

/// Display facts for one attribute attached to a product type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeAttributeDetails {
    pub attribute_id: AttributeId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
}
