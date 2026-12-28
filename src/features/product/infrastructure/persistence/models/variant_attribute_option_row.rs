use diesel::prelude::*;
use uuid::Uuid;

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::variant_attribute_options)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct VariantAttributeOptionRow {
    pub variant_id: Uuid,
    pub attribute_id: Uuid,
    pub option_id: Uuid,
}
