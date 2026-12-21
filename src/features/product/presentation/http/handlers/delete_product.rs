use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    features::product::{domain::ProductId, state::ProductState},
    shared::http::error::ApiError,
};

pub async fn delete_product(
    State(state): State<ProductState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let product_id = ProductId::from_uuid(id);

    state.delete_product.execute(product_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
