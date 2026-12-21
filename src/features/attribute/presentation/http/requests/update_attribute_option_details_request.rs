use garde::Validate;
use serde::Deserialize;

use crate::shared::http::request::fields::OptionalField;

#[derive(Debug, Default, Deserialize, Validate)]
#[serde(default)]
pub struct UpdateAttributeOptionDetailsRequest {
    #[garde(skip)]
    pub title_fa: OptionalField<String>,

    #[garde(skip)]
    pub title_en: OptionalField<String>,
}
