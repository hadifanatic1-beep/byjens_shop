use crate::{
    features::product_type::domain::ProductTypeStatus,
    shared::pagination::Pagination,
};

#[derive(Debug, Clone)]
pub struct ProductTypeListFilter {
    pub search: Option<String>,
    pub status: Option<ProductTypeStatus>,
    pub pagination: Pagination,
}
