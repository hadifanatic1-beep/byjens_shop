use axum::{
    Json,
    extract::{Path, State},
};
use garde::Validate;
use uuid::Uuid;

use crate::{
    features::product::{
        application::UpdateProductDetailsCommand,
        presentation::{requests::UpdateProductDetailsRequest, responses::ProductResponse},
        state::ProductState,
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn update_product_details(
    State(state): State<ProductState>,
    Path(id): Path<Uuid>,
    Json(request): Json<UpdateProductDetailsRequest>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    request
        .validate()
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    let command = UpdateProductDetailsCommand::from((id, request));

    let product = state.update_product_details.execute(command).await?;

    let response = ApiResponse::new(ProductResponse::from(product))
        .with_message("Product details updated successfully")
        .with_code("PRODUCT_DETAILS_UPDATED");

    Ok(Json(response))
}
