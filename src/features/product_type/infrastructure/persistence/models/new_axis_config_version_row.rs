use chrono::{DateTime, Utc};
use diesel::Insertable;
use uuid::Uuid;

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::product_type_axis_config_versions)]
pub struct NewAxisConfigVersionRow {
    pub id: Uuid,
    pub product_type_id: Uuid,
    pub version_no: i32,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub sealed_at: Option<DateTime<Utc>>,
}
