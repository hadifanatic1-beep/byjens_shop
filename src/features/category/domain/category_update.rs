use crate::shared::kernel::ProductTypeId;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CategoryUpdate {
    pub title_fa: Option<String>,
    pub title_en: Option<String>,
    pub slug: Option<String>,
    pub description: Option<Option<String>>,
    pub sort: Option<i32>,
    /// `None`: leave unchanged. `Some(None)`: clear the product type.
    /// `Some(Some(id))`: assign that product type.
    pub product_type_id: Option<Option<ProductTypeId>>,
}
