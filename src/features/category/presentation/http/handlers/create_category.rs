use axum::{Json, extract::State, http::StatusCode};
use garde::Validate;

use crate::{
    features::category::{
        application::CreateCategoryCommand,
        presentation::{requests::CreateCategoryRequest, responses::CategoryResponse},
        state::CategoryState,
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn create_category(
    State(state): State<CategoryState>,
    Json(request): Json<CreateCategoryRequest>,
) -> Result<(StatusCode, Json<ApiResponse<CategoryResponse>>), ApiError> {
    // 1. Validate request payload with garde
    request
        .validate()
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    // 2. Map request DTO to application command
    let command = CreateCategoryCommand::from(request);

    // 3. Execute use case
    let category = state.create_category.execute(command).await?;

    let response = ApiResponse::new(CategoryResponse::from(category))
        .with_message("Category created successfully")
        .with_code("CATEGORY_CREATED");

    Ok((StatusCode::CREATED, Json(response)))
}
