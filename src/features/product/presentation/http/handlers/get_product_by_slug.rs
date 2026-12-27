use axum::{Json, extract::State};

use crate::{
    features::product::{
        domain::ProductSlug, presentation::responses::ProductResponse, state::ProductState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn get_product_by_slug(
    State(state): State<ProductState>,
    ApiPath(slug): ApiPath<String>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    let slug = ProductSlug::new(slug)
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    let product = state.get_product_by_slug.execute(slug).await?;

    let product =
        product.ok_or_else(|| ApiError::not_found("PRODUCT_NOT_FOUND", "Product was not found"))?;

    let product = super::variant_enrichment::attach_product_variants(&state, product).await?;

    let response = ApiResponse::new(ProductResponse::from(product))
        .with_message("Product found successfully")
        .with_code("PRODUCT_FOUND");

    Ok(Json(response))
}
