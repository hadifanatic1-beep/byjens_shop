use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::features::product::{
    domain::ProductId,
    presentation::{requests::CreateProductVariantRequest, responses::ProductVariantResponse},
    state::ProductState,
};
use crate::shared::http::{
    error::ApiError,
    extractors::{ApiPath, ValidatedJson},
    response::ApiResponse,
};

pub async fn create_product_variant(
    State(state): State<ProductState>,
    ApiPath(product_id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<CreateProductVariantRequest>,
) -> Result<(StatusCode, Json<ApiResponse<ProductVariantResponse>>), ApiError> {
    let command = request.into_command(ProductId::from_uuid(product_id));

    let variant = state.create_product_variant.execute(command).await?;

    let variant = super::variant_enrichment::enrich_variant(&state, variant).await?;

    let response = ApiResponse::new(ProductVariantResponse::from(variant))
        .with_message("Product variant created successfully")
        .with_code("PRODUCT_VARIANT_CREATED");

    Ok((StatusCode::CREATED, Json(response)))
}
