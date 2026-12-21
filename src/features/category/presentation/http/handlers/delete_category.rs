use axum::{
    extract::{Path, State},
    http::StatusCode,
};

use uuid::Uuid;

use crate::{
    features::category::{domain::CategoryId, state::CategoryState},
    shared::http::error::ApiError,
};

pub async fn delete_category(
    State(state): State<CategoryState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let category_id = CategoryId::from_uuid(id);

    state.delete_category.execute(category_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
