use axum::{
    Json,
    extract::{Path, State},
};
use garde::Validate;
use uuid::Uuid;

use crate::{
    features::category::{
        application::UpdateCategoryDetailsCommand,
        presentation::{requests::UpdateCategoryDetailsRequest, responses::CategoryResponse},
        state::CategoryState,
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn update_category_details(
    State(state): State<CategoryState>,
    Path(id): Path<Uuid>,
    Json(request): Json<UpdateCategoryDetailsRequest>,
) -> Result<Json<ApiResponse<CategoryResponse>>, ApiError> {
    request
        .validate()
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    let command = UpdateCategoryDetailsCommand::from((id, request));
    let category = state.update_category_details.execute(command).await?;

    let response = ApiResponse::new(CategoryResponse::from(category))
        .with_message("Category details updated successfully")
        .with_code("CATEGORY_DETAILS_UPDATED");

    Ok(Json(response))
}
