use axum::{Json, extract::State, http::StatusCode};
use garde::Validate;

use crate::{
    features::product::{
        application::CreateProductCommand,
        presentation::{requests::CreateProductRequest, responses::ProductResponse},
        state::ProductState,
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn create_product(
    State(state): State<ProductState>,
    Json(request): Json<CreateProductRequest>,
) -> Result<(StatusCode, Json<ApiResponse<ProductResponse>>), ApiError> {
    request
        .validate()
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    let command = CreateProductCommand::from(request);

    let id = state.create_product.execute(command).await?;

    let product = state
        .get_product_by_id
        .execute(id)
        .await?
        .ok_or_else(|| ApiError::not_found("PRODUCT_NOT_FOUND", "Product was not found"))?;

    let response = ApiResponse::new(ProductResponse::from(product))
        .with_message("Product created successfully")
        .with_code("PRODUCT_CREATED");

    Ok((StatusCode::CREATED, Json(response)))
}
