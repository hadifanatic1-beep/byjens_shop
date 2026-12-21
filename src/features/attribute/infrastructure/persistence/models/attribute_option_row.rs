use diesel::prelude::*;
use uuid::Uuid;

use crate::schema::attribute_options;

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = attribute_options)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct AttributeOptionRow {
    pub id: Uuid,
    pub attribute_id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub sort_order: i32,
    pub is_active: bool,
}
