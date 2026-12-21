use axum::{
    Json,
    extract::{Path, State},
};
use garde::Validate;
use uuid::Uuid;

use crate::{
    features::category::{
        application::MoveCategoryToParentCommand,
        domain::CategoryId,
        presentation::{requests::MoveCategoryRequest, responses::CategoryResponse},
        state::CategoryState,
    },
    shared::{
        http::request::fields::RequiredField,
        http::{error::ApiError, response::ApiResponse},
    },
};

pub async fn move_category_to_parent(
    State(state): State<CategoryState>,
    Path(id): Path<Uuid>,
    Json(request): Json<MoveCategoryRequest>,
) -> Result<Json<ApiResponse<CategoryResponse>>, ApiError> {
    request
        .validate()
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    let new_parent_id = match request.new_parent_id {
        RequiredField::Null => None,
        RequiredField::Value(value) => Some(CategoryId::from_uuid(value)),
    };

    let command = MoveCategoryToParentCommand {
        category_id: CategoryId::from_uuid(id),
        new_parent_id,
    };

    let category = state.move_category_to_parent.execute(command).await?;

    let response = ApiResponse::new(CategoryResponse::from(category))
        .with_message("Category parent updated successfully")
        .with_code("CATEGORY_PARENT_UPDATED");

    Ok(Json(response))
}
