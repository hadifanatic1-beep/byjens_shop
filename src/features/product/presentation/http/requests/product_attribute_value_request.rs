use serde::Deserialize;
use uuid::Uuid;

use crate::features::{
    attribute::domain::{AttributeId, AttributeOptionId},
    product::application::ProductAttributeValueInput,
};

#[derive(Debug, Deserialize)]
pub struct ProductAttributeValueRequest {
    pub attribute_id: Uuid,

    #[serde(default)]
    pub option_id: Option<Uuid>,

    #[serde(default)]
    pub value: Option<String>,
}

impl From<ProductAttributeValueRequest> for ProductAttributeValueInput {
    fn from(request: ProductAttributeValueRequest) -> Self {
        Self {
            attribute_id: AttributeId::from_uuid(request.attribute_id),
            option_id: request.option_id.map(AttributeOptionId::from_uuid),
            value: request.value,
        }
    }
}
