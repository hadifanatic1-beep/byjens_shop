use garde::Validate;
use serde::Deserialize;

use crate::shared::http::fields::NullableField;

#[derive(Debug, Deserialize, Validate)]
pub struct CreateProductTypeRequest {
    #[garde(length(min = 1, max = 64))]
    pub code: String,

    #[garde(length(chars, min = 1, max = 128))]
    pub title_fa: String,

    #[garde(length(chars, min = 1, max = 128))]
    pub title_en: String,

    #[serde(default)]
    #[garde(skip)]
    pub description: NullableField<String>,
}
