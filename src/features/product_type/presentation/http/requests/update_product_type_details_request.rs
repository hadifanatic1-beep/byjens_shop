use garde::Validate;
use serde::Deserialize;

use crate::shared::http::fields::{NullableField, OptionalField};

#[derive(Debug, Default, Deserialize, Validate)]
#[serde(default)]
pub struct UpdateProductTypeDetailsRequest {
    #[garde(skip)]
    pub title_fa: OptionalField<String>,

    #[garde(skip)]
    pub title_en: OptionalField<String>,

    #[garde(skip)]
    pub description: NullableField<String>,
}
