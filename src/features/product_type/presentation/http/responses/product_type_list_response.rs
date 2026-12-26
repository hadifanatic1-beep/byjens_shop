use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    features::product_type::application::read_models::ProductTypeListItem,
    shared::pagination::PaginatedResult,
};

#[derive(Debug, Serialize)]
pub struct ProductTypeListItemResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub status: String,
    pub attributes_count: usize,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ProductTypeListItem> for ProductTypeListItemResponse {
    fn from(item: ProductTypeListItem) -> Self {
        Self {
            id: item.id.value(),
            code: item.code,
            title_fa: item.title_fa,
            title_en: item.title_en,
            status: item.status.as_str().to_owned(),
            attributes_count: item.attributes_count,
            created_at: item.created_at,
            updated_at: item.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProductTypeListResponse {
    pub items: Vec<ProductTypeListItemResponse>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
}

impl From<PaginatedResult<ProductTypeListItem>> for ProductTypeListResponse {
    fn from(result: PaginatedResult<ProductTypeListItem>) -> Self {
        Self {
            items: result
                .items
                .into_iter()
                .map(ProductTypeListItemResponse::from)
                .collect(),
            total: result.total,
            page: result.page,
            per_page: result.per_page,
        }
    }
}
