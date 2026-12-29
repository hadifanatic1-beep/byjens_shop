use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = crate::schema::product_type_axis_config_versions)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct AxisConfigVersionRow {
    pub id: Uuid,
    pub product_type_id: Uuid,
    pub version_no: i32,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub sealed_at: Option<DateTime<Utc>>,
}
