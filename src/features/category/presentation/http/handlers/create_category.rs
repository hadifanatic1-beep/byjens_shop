use axum::{Json, extract::State, http::StatusCode};

use crate::{
    features::category::{
        application::CreateCategoryCommand,
        presentation::{requests::CreateCategoryRequest, responses::CategoryResponse},
        state::CategoryState,
    },
    shared::http::{error::ApiError, extractors::ValidatedJson, response::ApiResponse},
};

pub async fn create_category(
    State(state): State<CategoryState>,
    ValidatedJson(request): ValidatedJson<CreateCategoryRequest>,
) -> Result<(StatusCode, Json<ApiResponse<CategoryResponse>>), ApiError> {
    let command = CreateCategoryCommand::from(request);

    let category = state.create_category.execute(command).await?;

    let response = ApiResponse::new(CategoryResponse::from(category))
        .with_message("Category created successfully")
        .with_code("CATEGORY_CREATED");

    Ok((StatusCode::CREATED, Json(response)))
}
