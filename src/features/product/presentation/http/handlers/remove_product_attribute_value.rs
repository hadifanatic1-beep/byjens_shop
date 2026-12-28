use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product::{
        application::RemoveProductAttributeValueCommand, domain::ProductId,
        presentation::responses::ProductResponse, state::ProductState,
    },
    shared::{
        http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
        kernel::AttributeId,
    },
};

pub async fn remove_product_attribute_value(
    State(state): State<ProductState>,
    ApiPath((product_id, attribute_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    let command = RemoveProductAttributeValueCommand {
        product_id: ProductId::from_uuid(product_id),
        attribute_id: AttributeId::from_uuid(attribute_id),
    };

    let product = state
        .remove_product_attribute_value
        .execute(command)
        .await?;

    let product = super::variant_enrichment::attach_product_variants(&state, product).await?;

    let response = ApiResponse::new(ProductResponse::from(product))
        .with_message("Product attribute value removed successfully")
        .with_code("PRODUCT_ATTRIBUTE_VALUE_REMOVED");

    Ok(Json(response))
}
