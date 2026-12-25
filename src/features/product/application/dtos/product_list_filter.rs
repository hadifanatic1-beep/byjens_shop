use crate::shared::{kernel::CategoryId, pagination::Pagination};

#[derive(Debug, Clone)]
pub struct ProductListFilter {
    pub pagination: Pagination,
    pub category_id: Option<CategoryId>,
    /// Case-insensitive substring matched against title (fa/en) and slug.
    pub search: Option<String>,
}
