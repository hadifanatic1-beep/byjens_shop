use garde::Validate;
use serde::Deserialize;
use uuid::Uuid;

use crate::shared::http::request::fields::RequiredField;

#[derive(Debug, Deserialize, Validate)]
pub struct MoveCategoryRequest {
    #[garde(skip)]
    pub new_parent_id: RequiredField<Uuid>,
}
