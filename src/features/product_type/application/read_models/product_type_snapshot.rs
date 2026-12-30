use crate::{
    features::product_type::domain::{AxisConfigVersionId, ProductTypeStatus},
    shared::kernel::AttributeId,
};

/// One attribute link of a product type, with the semantics the
/// product type assigns to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeAttributeLink {
    pub attribute_id: AttributeId,
    /// Products of this type must carry a value for this attribute.
    /// When the attribute is also a variant axis, the requirement
    /// applies at variant level instead of product level.
    pub is_required: bool,
    /// This attribute distinguishes variants of products of this type.
    pub is_variant_axis: bool,
}

/// The facts product validation needs about a product type: whether
/// it may be used (active), which attributes products of this type
/// may carry with each link's required/axis semantics, and which
/// sealed axis configuration version is currently published for new
/// products to bind to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductTypeSnapshot {
    pub status: ProductTypeStatus,
    pub attributes: Vec<ProductTypeAttributeLink>,
    /// The product type's current (sealed) axis configuration version,
    /// from its current-version pointer. `None` when the type has never
    /// sealed a version.
    pub current_axis_config_version_id: Option<AxisConfigVersionId>,
}
