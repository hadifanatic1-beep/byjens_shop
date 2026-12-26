use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product_type::{
        domain::ProductTypeId, presentation::http::responses::ProductTypeResponse,
        state::ProductTypeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn get_product_type_by_id(
    State(state): State<ProductTypeState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<ProductTypeResponse>>, ApiError> {
    let product_type_id = ProductTypeId::from_uuid(id);

    let product_type = state
        .get_product_type_by_id
        .execute(product_type_id)
        .await?;

    let product_type = product_type.ok_or_else(|| {
        ApiError::not_found("PRODUCT_TYPE_NOT_FOUND", "Product type was not found")
    })?;

    let response = ApiResponse::new(ProductTypeResponse::from(product_type))
        .with_message("Product type found successfully")
        .with_code("PRODUCT_TYPE_FOUND");

    Ok(Json(response))
}
