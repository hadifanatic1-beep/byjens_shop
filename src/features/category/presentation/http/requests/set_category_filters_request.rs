use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

/// Replaces a category's whole filter configuration. Order matters:
/// attributes are stored in list order (`sort_order` 1..=n). An empty
/// list clears all filters.
#[derive(Debug, Deserialize, Validate)]
pub struct SetCategoryFiltersRequest {
    #[garde(skip)]
    pub attribute_ids: Vec<Uuid>,
}
