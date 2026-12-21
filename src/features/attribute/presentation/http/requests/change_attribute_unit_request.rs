use garde::Validate;
use serde::Deserialize;

use crate::shared::http::request::fields::RequiredField;

#[derive(Debug, Deserialize, Validate)]
pub struct ChangeAttributeUnitRequest {
    #[serde(deserialize_with = "RequiredField::deserialize")]
    #[garde(skip)]
    pub unit: RequiredField<String>,
}
