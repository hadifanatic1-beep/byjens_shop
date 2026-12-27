use diesel::prelude::*;
use uuid::Uuid;

/// One product→category membership row (junction). `created_at` is
/// deliberately not selected: membership order comes from the query
/// ordering, and the aggregate only stores the category ids.
#[derive(Debug, Clone, Queryable)]
#[diesel(table_name = crate::schema::product_categories)]
pub struct ProductCategoryRow {
    pub product_id: Uuid,
    pub category_id: Uuid,
}
