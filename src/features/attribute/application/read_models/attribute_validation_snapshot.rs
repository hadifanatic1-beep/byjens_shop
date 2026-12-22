use crate::features::attribute::domain::{
    AttributeDataType, AttributeId, AttributeOptionId, AttributeStatus,
};

/// Option-level facts needed to validate an attribute value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeValidationOption {
    pub id: AttributeOptionId,
    pub is_active: bool,
}

/// Read model carrying exactly the attribute facts that value
/// validation needs: lifecycle status, data type, and per-option
/// activity.
///
/// The attribute read side answers product's validation query through
/// this snapshot instead of materializing the write-side aggregate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeValidationSnapshot {
    pub attribute_id: AttributeId,
    pub status: AttributeStatus,
    pub data_type: AttributeDataType,
    pub options: Vec<AttributeValidationOption>,
}
