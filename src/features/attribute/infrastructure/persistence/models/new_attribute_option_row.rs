use diesel::Insertable;
use uuid::Uuid;

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::attribute_options)]
pub struct NewAttributeOptionRow {
    pub id: Uuid,
    pub attribute_id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub sort_order: i32,
    pub is_active: bool,
}
