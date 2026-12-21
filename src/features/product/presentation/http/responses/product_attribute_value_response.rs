use serde::Serialize;
use uuid::Uuid;

use crate::features::product::domain::ProductAttributeValue;

#[derive(Debug, Serialize)]
pub struct ProductAttributeValueResponse {
    pub attribute_id: Uuid,
    pub option_id: Option<Uuid>,
    pub value: Option<String>,
}

impl From<&ProductAttributeValue> for ProductAttributeValueResponse {
    fn from(value: &ProductAttributeValue) -> Self {
        Self {
            attribute_id: value.attribute_id().value(),
            option_id: value.option_id().map(|option_id| option_id.value()),
            value: value.value().map(str::to_owned),
        }
    }
}
