use crate::{features::product_type::domain::ProductTypeStatus, shared::kernel::AttributeId};

/// The facts product validation needs about a product type: whether
/// it may be used (active) and which attributes products of this
/// type may carry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeSnapshot {
    pub status: ProductTypeStatus,
    pub attribute_ids: Vec<AttributeId>,
}
