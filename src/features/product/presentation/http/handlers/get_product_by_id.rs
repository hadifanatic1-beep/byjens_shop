use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product::{
        domain::ProductId, presentation::responses::ProductResponse, state::ProductState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

use super::load_attribute_details;

pub async fn get_product_by_id(
    State(state): State<ProductState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    let product_id = ProductId::from_uuid(id);

    let product = state.get_product_by_id.execute(product_id).await?;

    let product =
        product.ok_or_else(|| ApiError::not_found("PRODUCT_NOT_FOUND", "Product was not found"))?;

    let details = load_attribute_details(&state, std::slice::from_ref(&product)).await?;

    let response = ApiResponse::new(ProductResponse::enriched(product, &details))
        .with_message("Product found successfully")
        .with_code("PRODUCT_FOUND");

    Ok(Json(response))
}
