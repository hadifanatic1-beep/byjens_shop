use axum::{Json, extract::State};
use uuid::Uuid;

use crate::features::product::{
    domain::{ProductId, ProductVariantId},
    presentation::{requests::UpdateProductVariantRequest, responses::ProductVariantResponse},
    state::ProductState,
};
use crate::shared::http::{
    error::ApiError,
    extractors::{ApiPath, ValidatedJson},
    response::ApiResponse,
};

pub async fn update_product_variant(
    State(state): State<ProductState>,
    ApiPath((product_id, variant_id)): ApiPath<(Uuid, Uuid)>,
    ValidatedJson(request): ValidatedJson<UpdateProductVariantRequest>,
) -> Result<Json<ApiResponse<ProductVariantResponse>>, ApiError> {
    let command = request.into_command(
        ProductId::from_uuid(product_id),
        ProductVariantId::from_uuid(variant_id),
    );

    let variant = state.update_product_variant.execute(command).await?;

    let variant = super::variant_enrichment::enrich_variant(&state, variant).await?;

    let response = ApiResponse::new(ProductVariantResponse::from(variant))
        .with_message("Product variant updated successfully")
        .with_code("PRODUCT_VARIANT_UPDATED");

    Ok(Json(response))
}
