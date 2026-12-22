use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::category::{
        domain::CategoryId, presentation::responses::CategoryResponse, state::CategoryState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn get_category_children(
    State(state): State<CategoryState>,
    ApiPath(parent_id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<Vec<CategoryResponse>>>, ApiError> {
    let parent_id = CategoryId::from_uuid(parent_id);

    let categories = state.get_category_children.execute(parent_id).await?;

    let response = ApiResponse::new(categories.into_iter().map(CategoryResponse::from).collect())
        .with_message("Category children retrieved successfully")
        .with_code("CATEGORY_CHILDREN_RETRIEVED");

    Ok(Json(response))
}
