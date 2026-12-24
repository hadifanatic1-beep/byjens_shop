use garde::Validate;
use serde::Deserialize;

use crate::{
    features::attribute::presentation::http::requests::AddAttributeOptionRequest,
    shared::http::fields::NullableField,
};

#[derive(Debug, Deserialize, Validate)]
pub struct CreateAttributeRequest {
    #[garde(length(min = 1, max = 64))]
    pub code: String,

    #[garde(length(chars, min = 1, max = 128))]
    pub title_fa: String,

    #[garde(length(chars, min = 1, max = 128))]
    pub title_en: String,

    #[serde(default)]
    #[garde(skip)]
    pub description: NullableField<String>,

    #[garde(length(min = 1, max = 32))]
    pub data_type: String,

    #[serde(default)]
    #[garde(skip)]
    pub unit: NullableField<String>,

    #[garde(dive)]
    pub options: Option<Vec<AddAttributeOptionRequest>>,
}
