use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    features::attribute::application::read_models::AttributeListItem,
    shared::pagination::PaginatedResult,
};

#[derive(Debug, Serialize)]
pub struct AttributeListItemResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: String,
    pub status: String,
    pub options_count: usize,
    pub active_options_count: usize,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<AttributeListItem> for AttributeListItemResponse {
    fn from(item: AttributeListItem) -> Self {
        Self {
            id: item.id.value(),
            code: item.code,
            title_fa: item.title_fa,
            title_en: item.title_en,
            data_type: item.data_type.as_str().to_owned(),
            status: item.status.as_str().to_owned(),
            options_count: item.options_count,
            active_options_count: item.active_options_count,
            created_at: item.created_at,
            updated_at: item.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AttributeListResponse {
    pub items: Vec<AttributeListItemResponse>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
}

impl From<PaginatedResult<AttributeListItem>> for AttributeListResponse {
    fn from(result: PaginatedResult<AttributeListItem>) -> Self {
        Self {
            items: result
                .items
                .into_iter()
                .map(AttributeListItemResponse::from)
                .collect(),
            total: result.total,
            page: result.page,
            per_page: result.per_page,
        }
    }
}
