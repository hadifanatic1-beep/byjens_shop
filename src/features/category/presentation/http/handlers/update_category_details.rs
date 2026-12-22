use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::category::{
        application::UpdateCategoryDetailsCommand,
        presentation::{requests::UpdateCategoryDetailsRequest, responses::CategoryResponse},
        state::CategoryState,
    },
    shared::http::{
        error::ApiError,
        extractors::{ApiPath, ValidatedJson},
        response::ApiResponse,
    },
};

pub async fn update_category_details(
    State(state): State<CategoryState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<UpdateCategoryDetailsRequest>,
) -> Result<Json<ApiResponse<CategoryResponse>>, ApiError> {
    let command = UpdateCategoryDetailsCommand::from((id, request));
    let category = state.update_category_details.execute(command).await?;

    let response = ApiResponse::new(CategoryResponse::from(category))
        .with_message("Category details updated successfully")
        .with_code("CATEGORY_DETAILS_UPDATED");

    Ok(Json(response))
}
