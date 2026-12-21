use garde::Validate;
use serde::Deserialize;

#[derive(Debug, Default, Deserialize, Validate)]
#[serde(default)]
pub struct ListAttributesQuery {
    #[garde(skip)]
    pub search: Option<String>,

    #[garde(skip)]
    pub status: Option<String>,

    #[garde(skip)]
    pub data_type: Option<String>,

    #[garde(skip)]
    pub page: Option<u32>,

    #[garde(skip)]
    pub per_page: Option<u32>,
}
