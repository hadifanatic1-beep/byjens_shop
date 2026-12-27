use serde::Deserialize;

/// Optional link semantics for attaching an attribute to a product
/// type. The body is optional as a whole: attaching without a body
/// (or without a flag) defaults that flag to `false`.
#[derive(Debug, Default, Deserialize)]
pub struct AttachAttributeToProductTypeRequest {
    #[serde(default)]
    pub is_required: Option<bool>,

    #[serde(default)]
    pub is_variant_axis: Option<bool>,
}
