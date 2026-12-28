use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product::{
        application::UpdateProductDetailsCommand,
        presentation::{requests::UpdateProductDetailsRequest, responses::ProductResponse},
        state::ProductState,
    },
    shared::http::{
        error::ApiError,
        extractors::{ApiPath, ValidatedJson},
        response::ApiResponse,
    },
};

pub async fn update_product_details(
    State(state): State<ProductState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<UpdateProductDetailsRequest>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    let command = UpdateProductDetailsCommand::from((id, request));

    let product = state.update_product_details.execute(command).await?;

    let product = super::variant_enrichment::attach_product_variants(&state, product).await?;

    let response = ApiResponse::new(ProductResponse::from(product))
        .with_message("Product details updated successfully")
        .with_code("PRODUCT_DETAILS_UPDATED");

    Ok(Json(response))
}
