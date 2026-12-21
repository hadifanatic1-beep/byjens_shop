use axum::{
    Json,
    extract::{Path, State},
};
use uuid::Uuid;

use crate::{
    features::product::{
        domain::ProductId, presentation::responses::ProductResponse, state::ProductState,
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn get_product_by_id(
    State(state): State<ProductState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    let product_id = ProductId::from_uuid(id);

    let product = state.get_product_by_id.execute(product_id).await?;

    let product =
        product.ok_or_else(|| ApiError::not_found("PRODUCT_NOT_FOUND", "Product was not found"))?;

    let response = ApiResponse::new(ProductResponse::from(product))
        .with_message("Product found successfully")
        .with_code("PRODUCT_FOUND");

    Ok(Json(response))
}
