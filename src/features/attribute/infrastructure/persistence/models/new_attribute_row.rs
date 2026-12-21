use chrono::{DateTime, Utc};
use diesel::Insertable;
use uuid::Uuid;

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::attributes)]
pub struct NewAttributeRow {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub description: Option<String>,
    pub data_type: String,
    pub unit: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
