use axum::{
    Json,
    extract::{Path, State},
};
use uuid::Uuid;

use crate::{
    features::category::{
        domain::CategoryId, presentation::responses::CategoryResponse, state::CategoryState,
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn get_category_by_id(
    State(state): State<CategoryState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<CategoryResponse>>, ApiError> {
    let category_id = CategoryId::from_uuid(id);

    let category = state.get_category_by_id.execute(category_id).await?;

    let category =
        category.ok_or_else(|| ApiError::not_found("CATEGORY_NOT_FOUND", "Category not found"))?;

    let response = ApiResponse::new(CategoryResponse::from(category))
        .with_message("Category found successfully")
        .with_code("CATEGORY_FOUND");

    Ok(Json(response))
}
