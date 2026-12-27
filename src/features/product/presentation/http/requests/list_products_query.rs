use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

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

    /// Only products assigned to exactly this category (membership
    /// is not inherited from parent categories).
    #[garde(skip)]
    pub category_id: Option<Uuid>,

    /// Case-insensitive substring matched against titles and slug.
    #[garde(skip)]
    pub search: Option<String>,
}
