use axum::{Json, extract::State};

use crate::{
    features::category::{presentation::responses::CategoryTreeResponse, state::CategoryState},
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn get_category_tree(
    State(state): State<CategoryState>,
) -> Result<Json<ApiResponse<Vec<CategoryTreeResponse>>>, ApiError> {
    let tree = state.get_category_tree.execute().await?;

    let response = ApiResponse::new(tree.into_iter().map(CategoryTreeResponse::from).collect())
        .with_code("CATEGORY_TREE_RETRIEVED")
        .with_message("Category tree retrieved successfully");

    Ok(Json(response))
}
