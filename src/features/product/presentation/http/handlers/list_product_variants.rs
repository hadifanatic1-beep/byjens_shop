use axum::{Json, extract::State};
use uuid::Uuid;

use crate::features::product::{
    domain::ProductId, presentation::responses::ProductVariantResponse, state::ProductState,
};
use crate::shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse};

pub async fn list_product_variants(
    State(state): State<ProductState>,
    ApiPath(product_id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<Vec<ProductVariantResponse>>>, ApiError> {
    let variants = state
        .list_product_variants
        .execute(ProductId::from_uuid(product_id))
        .await?;

    let variants = super::variant_enrichment::enrich_variants(&state, variants).await?;

    let response = ApiResponse::new(
        variants
            .into_iter()
            .map(ProductVariantResponse::from)
            .collect(),
    )
    .with_message("Product variants retrieved successfully")
    .with_code("PRODUCT_VARIANTS_RETRIEVED");

    Ok(Json(response))
}
