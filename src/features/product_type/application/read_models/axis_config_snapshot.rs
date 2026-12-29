use chrono::{DateTime, Utc};

use crate::{
    features::product_type::domain::{AxisConfigStatus, AxisConfigVersionId, AxisConfigVersionNo},
    shared::kernel::{AttributeId, ProductTypeId},
};

/// A full axis configuration version: its identity, lifecycle, and
/// the ordered attributes acting as variant axes in this version.
/// Sealed versions never change, so a snapshot is a stable
/// historical record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxisConfigSnapshot {
    pub version_id: AxisConfigVersionId,
    pub product_type_id: ProductTypeId,
    pub version_no: AxisConfigVersionNo,
    pub status: AxisConfigStatus,
    /// Axis attribute ids in configuration order.
    pub attribute_ids: Vec<AttributeId>,
    pub created_at: DateTime<Utc>,
    pub sealed_at: Option<DateTime<Utc>>,
}

/// One entry in a product type's axis configuration history: every
/// version ever created (the editable draft, if any, plus all
/// sealed versions), ordered by version number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxisConfigVersionSummary {
    pub version_id: AxisConfigVersionId,
    pub product_type_id: ProductTypeId,
    pub version_no: AxisConfigVersionNo,
    pub status: AxisConfigStatus,
    pub axis_count: usize,
    pub created_at: DateTime<Utc>,
    pub sealed_at: Option<DateTime<Utc>>,
}
