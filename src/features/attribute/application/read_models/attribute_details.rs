use crate::features::attribute::domain::{AttributeDataType, AttributeId, AttributeOptionId};

/// Option-level display facts for one attribute option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeOptionDetails {
    pub id: AttributeOptionId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

/// Display facts for one attribute.
///
/// Used to enrich cross-feature responses (for example the attribute
/// values embedded in a product response) with the attribute's code,
/// titles, data type, unit, and options — without loading the
/// write-side aggregate or exposing its lifecycle rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeDetails {
    pub attribute_id: AttributeId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: AttributeDataType,
    pub unit: Option<String>,
    pub options: Vec<AttributeOptionDetails>,
}
