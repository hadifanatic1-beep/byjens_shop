use garde::Validate;
use serde::Deserialize;

#[derive(Debug, Deserialize, Validate)]
pub struct ReorderCategoryRequest {
    #[garde(range(min = 0))]
    pub new_sort: i32,
}
