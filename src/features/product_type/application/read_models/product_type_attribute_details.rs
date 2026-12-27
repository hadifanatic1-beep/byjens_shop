use crate::shared::kernel::AttributeId;

/// Display facts for one attribute attached to a product type,
/// including the link semantics the product type assigns to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeAttributeDetails {
    pub attribute_id: AttributeId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub is_required: bool,
    pub is_variant_axis: bool,
}
