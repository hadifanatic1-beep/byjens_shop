use diesel::Insertable;
use uuid::Uuid;

use crate::features::{
    attribute::domain::AttributeOptionId, product::domain::ProductAttributeValue,
};

#[derive(Debug, Clone, Insertable)]
#[diesel(table_name = crate::schema::product_attribute_values)]
pub struct NewProductAttributeValueRow {
    pub product_id: Uuid,
    pub attribute_id: Uuid,
    pub option_id: Option<Uuid>,
    pub value: Option<String>,
}

impl NewProductAttributeValueRow {
    pub fn for_product(product_id: Uuid, value: &ProductAttributeValue) -> Self {
        Self {
            product_id,
            attribute_id: value.attribute_id().value(),
            option_id: value.option_id().map(AttributeOptionId::value),
            value: value.value().map(str::to_owned),
        }
    }
}
