use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use garde::Validate;
use uuid::Uuid;

use crate::{
    features::category::{
        application::ReorderCategoryCommand, domain::CategoryId,
        presentation::requests::ReorderCategoryRequest, state::CategoryState,
    },
    shared::http::error::ApiError,
};

pub async fn reorder_category(
    State(state): State<CategoryState>,
    Path(id): Path<Uuid>,
    Json(request): Json<ReorderCategoryRequest>,
) -> Result<StatusCode, ApiError> {
    request
        .validate()
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    let command = ReorderCategoryCommand {
        id: CategoryId::from_uuid(id),
        new_sort: request.new_sort,
    };

    state.reorder_category.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
