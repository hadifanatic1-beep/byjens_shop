use crate::shared::{kernel::CategoryId, pagination::Pagination};

#[derive(Debug, Clone)]
pub struct ProductListFilter {
    pub pagination: Pagination,
    /// Exact category membership: only products assigned to this
    /// category match (no parent/child inheritance).
    pub category_id: Option<CategoryId>,
    /// Case-insensitive substring matched against title (fa/en) and slug.
    pub search: Option<String>,
}
