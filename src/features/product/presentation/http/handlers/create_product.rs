use axum::{Json, extract::State, http::StatusCode};

use crate::{
    features::product::{
        application::CreateProductCommand,
        presentation::{requests::CreateProductRequest, responses::ProductResponse},
        state::ProductState,
    },
    shared::http::{error::ApiError, extractors::ValidatedJson, response::ApiResponse},
};

use super::load_attribute_details;

pub async fn create_product(
    State(state): State<ProductState>,
    ValidatedJson(request): ValidatedJson<CreateProductRequest>,
) -> Result<(StatusCode, Json<ApiResponse<ProductResponse>>), ApiError> {
    let command = CreateProductCommand::from(request);

    let id = state.create_product.execute(command).await?;

    let product = state
        .get_product_by_id
        .execute(id)
        .await?
        .ok_or_else(|| ApiError::not_found("PRODUCT_NOT_FOUND", "Product was not found"))?;

    let details = load_attribute_details(&state, std::slice::from_ref(&product)).await?;

    let response = ApiResponse::new(ProductResponse::enriched(product, &details))
        .with_message("Product created successfully")
        .with_code("PRODUCT_CREATED");

    Ok((StatusCode::CREATED, Json(response)))
}
