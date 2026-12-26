use axum::{Json, extract::State};

use crate::{
    features::product_type::{
        domain::ProductTypeCode,
        presentation::http::responses::ProductTypeResponse,
        state::ProductTypeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn get_product_type_by_code(
    State(state): State<ProductTypeState>,
    ApiPath(code): ApiPath<String>,
) -> Result<Json<ApiResponse<ProductTypeResponse>>, ApiError> {
    let code = ProductTypeCode::new(code).map_err(|error| {
        ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string())
    })?;

    let product_type = state.get_product_type_by_code.execute(code).await?;

    let response = ApiResponse::new(ProductTypeResponse::from(product_type))
        .with_message("Product type retrieved successfully")
        .with_code("PRODUCT_TYPE_RETRIEVED");

    Ok(Json(response))
}
