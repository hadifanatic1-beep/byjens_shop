use chrono::{DateTime, Utc};

use crate::features::product_type::domain::{ProductTypeId, ProductTypeStatus};

#[derive(Debug, Clone)]
pub struct ProductTypeListItem {
    pub id: ProductTypeId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub status: ProductTypeStatus,
    pub attributes_count: usize,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
