use garde::Validate;
use serde::Deserialize;

#[derive(Debug, Default, Deserialize, Validate)]
#[serde(default)]
pub struct PaginationQuery {
    #[garde(skip)]
    pub page: Option<u32>,
    #[garde(skip)]
    pub per_page: Option<u32>,
}
