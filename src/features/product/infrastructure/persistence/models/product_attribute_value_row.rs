use diesel::prelude::*;
use uuid::Uuid;

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::product_attribute_values)]
#[diesel(primary_key(product_id, attribute_id))]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct ProductAttributeValueRow {
    pub product_id: Uuid,
    pub attribute_id: Uuid,
    pub option_id: Option<Uuid>,
    pub value: Option<String>,
}
