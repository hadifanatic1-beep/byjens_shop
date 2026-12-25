/// A not-yet-validated product image as supplied by the caller. Turned
/// into a domain `ProductImage` (which owns URL/alt-text rules) by the
/// create/update use cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductImageInput {
    pub url: String,
    pub alt_text: Option<String>,
}
