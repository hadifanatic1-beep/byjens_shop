use chrono::{DateTime, Utc};

use crate::features::attribute::domain::{AttributeDataType, AttributeId, AttributeStatus};

#[derive(Debug, Clone)]
pub struct AttributeListItem {
    pub id: AttributeId,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub data_type: AttributeDataType,
    pub status: AttributeStatus,
    pub options_count: usize,
    pub active_options_count: usize,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
