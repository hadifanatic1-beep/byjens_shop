use garde::Validate;
use serde::Deserialize;

#[derive(Debug, Deserialize, Validate)]
pub struct AddAttributeOptionRequest {
    #[garde(length(min = 1, max = 64))]
    pub code: String,

    #[garde(length(chars, min = 1, max = 128))]
    pub title_fa: String,

    #[garde(length(chars, min = 1, max = 128))]
    pub title_en: String,
}
