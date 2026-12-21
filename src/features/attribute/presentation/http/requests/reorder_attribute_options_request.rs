use garde::Validate;
use serde::Deserialize;

#[derive(Debug, Deserialize, Validate)]
pub struct ReorderAttributeOptionsRequest {
    #[garde(range(min = 1))]
    pub new_position: i32,
}
