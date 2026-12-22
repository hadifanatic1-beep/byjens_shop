use garde::Validate;
use serde::Deserialize;

/// Query string of `GET /products`.
///
/// Both fields are optional and default to the pagination defaults;
/// the query lives in the presentation layer next to the other
/// request models.
#[derive(Debug, Default, Deserialize, Validate)]
#[serde(default)]
pub struct ListProductsQuery {
    #[garde(skip)]
    pub page: Option<u32>,

    #[garde(skip)]
    pub per_page: Option<u32>,
}
