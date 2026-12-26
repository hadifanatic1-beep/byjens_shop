use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product_type::{
        domain::ProductTypeId,
        presentation::http::responses::ProductTypeAttributeResponse,
        state::ProductTypeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn list_product_type_attributes(
    State(state): State<ProductTypeState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<Vec<ProductTypeAttributeResponse>>>, ApiError> {
    let product_type_id = ProductTypeId::from_uuid(id);

    let attributes = state
        .list_product_type_attributes
        .execute(product_type_id)
        .await?;

    let response = ApiResponse::new(
        attributes
            .into_iter()
            .map(ProductTypeAttributeResponse::from)
            .collect::<Vec<_>>(),
    )
    .with_message("Product type attributes retrieved successfully")
    .with_code("PRODUCT_TYPE_ATTRIBUTES_RETRIEVED");

    Ok(Json(response))
}
