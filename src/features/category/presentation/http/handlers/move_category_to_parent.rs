use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::category::{
        application::MoveCategoryToParentCommand,
        domain::CategoryId,
        presentation::{requests::MoveCategoryRequest, responses::CategoryResponse},
        state::CategoryState,
    },
    shared::http::{
        error::ApiError,
        extractors::{ApiPath, ValidatedJson},
        response::ApiResponse,
    },
};

pub async fn move_category_to_parent(
    State(state): State<CategoryState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<MoveCategoryRequest>,
) -> Result<Json<ApiResponse<CategoryResponse>>, ApiError> {
    let new_parent_id = request
        .new_parent_id
        .into_option()
        .map(CategoryId::from_uuid);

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
