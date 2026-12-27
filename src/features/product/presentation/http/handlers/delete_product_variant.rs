use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::features::product::{
    application::DeleteProductVariantCommand,
    domain::{ProductId, ProductVariantId},
    state::ProductState,
};
use crate::shared::http::{error::ApiError, extractors::ApiPath};

pub async fn delete_product_variant(
    State(state): State<ProductState>,
    ApiPath((product_id, variant_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let command = DeleteProductVariantCommand {
        product_id: ProductId::from_uuid(product_id),
        variant_id: ProductVariantId::from_uuid(variant_id),
    };

    state.delete_product_variant.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
