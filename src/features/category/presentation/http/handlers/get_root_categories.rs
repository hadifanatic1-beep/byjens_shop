use axum::{Json, extract::State};

use crate::{
    features::category::{presentation::responses::CategoryResponse, state::CategoryState},
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn get_root_categories(
    State(state): State<CategoryState>,
) -> Result<Json<ApiResponse<Vec<CategoryResponse>>>, ApiError> {
    let categories = state.get_root_categories.execute().await?;

    let response = ApiResponse::new(
        categories
            .into_iter()
            .map(CategoryResponse::from)
            .collect::<Vec<_>>(),
    )
    .with_message("Root categories retrieved successfully")
    .with_code("ROOT_CATEGORIES_RETRIEVED");

    Ok(Json(response))
}
