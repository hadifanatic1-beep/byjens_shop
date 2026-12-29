use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize, Validate)]
pub struct AddAxisToAxisConfigRequest {
    #[garde(skip)]
    pub attribute_id: Uuid,
}
