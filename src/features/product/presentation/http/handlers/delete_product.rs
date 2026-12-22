use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product::{domain::ProductId, state::ProductState},
    shared::http::{error::ApiError, extractors::ApiPath},
};

pub async fn delete_product(
    State(state): State<ProductState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    let product_id = ProductId::from_uuid(id);

    state.delete_product.execute(product_id).await?;

    Ok(StatusCode::NO_CONTENT)
}
