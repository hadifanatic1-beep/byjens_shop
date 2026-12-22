use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::category::{
        domain::CategoryId, presentation::responses::CategoryTreeResponse, state::CategoryState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn get_category_subtree(
    State(state): State<CategoryState>,
    ApiPath(root_id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<CategoryTreeResponse>>, ApiError> {
    let root_id = CategoryId::from_uuid(root_id);

    let subtree = state.get_category_subtree.execute(root_id).await?;

    let response = ApiResponse::new(CategoryTreeResponse::from(subtree))
        .with_code("CATEGORY_SUBTREE_RETRIEVED")
        .with_message("Category subtree retrieved successfully");

    Ok(Json(response))
}
