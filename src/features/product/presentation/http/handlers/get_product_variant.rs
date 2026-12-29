use axum::{Json, extract::State};
use uuid::Uuid;

use crate::features::product::{
    domain::{ProductId, ProductVariantId},
    presentation::responses::ProductVariantResponse,
    state::ProductState,
};
use crate::shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse};

pub async fn get_product_variant(
    State(state): State<ProductState>,
    ApiPath((product_id, variant_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<ProductVariantResponse>>, ApiError> {
    let variant = state
        .get_product_variant
        .execute(
            ProductId::from_uuid(product_id),
            ProductVariantId::from_uuid(variant_id),
        )
        .await?;

    let variant = super::variant_enrichment::enrich_variant(&state, variant).await?;

    let response = ApiResponse::new(ProductVariantResponse::from(variant))
        .with_message("Product variant found successfully")
        .with_code("PRODUCT_VARIANT_FOUND");

    Ok(Json(response))
}
