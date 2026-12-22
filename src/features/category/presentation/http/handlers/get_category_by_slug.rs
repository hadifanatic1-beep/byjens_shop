use axum::{
    Json,
    extract::{Path, State},
};

use crate::{
    features::category::{
        domain::CategorySlug, presentation::responses::CategoryResponse, state::CategoryState,
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn get_category_by_slug(
    State(state): State<CategoryState>,
    Path(slug): Path<String>,
) -> Result<Json<ApiResponse<CategoryResponse>>, ApiError> {
    let slug = CategorySlug::new(slug)
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error))?;

    let category = state.get_category_by_slug.execute(slug).await?;

    let category =
        category.ok_or_else(|| ApiError::not_found("CATEGORY_NOT_FOUND", "Category not found"))?;

    let response = ApiResponse::new(CategoryResponse::from(category))
        .with_message("Category retrieved successfully")
        .with_code("CATEGORY_RETRIEVED");

    Ok(Json(response))
}
