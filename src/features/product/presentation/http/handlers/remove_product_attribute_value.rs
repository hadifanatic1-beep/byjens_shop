use axum::{
    Json,
    extract::{Path, State},
};
use uuid::Uuid;

use crate::{
    features::{
        attribute::domain::AttributeId,
        product::{
            application::RemoveProductAttributeValueCommand, domain::ProductId,
            presentation::responses::ProductResponse, state::ProductState,
        },
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn remove_product_attribute_value(
    State(state): State<ProductState>,
    Path((product_id, attribute_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    let command = RemoveProductAttributeValueCommand {
        product_id: ProductId::from_uuid(product_id),
        attribute_id: AttributeId::from_uuid(attribute_id),
    };

    let product = state
        .remove_product_attribute_value
        .execute(command)
        .await?;

    let response = ApiResponse::new(ProductResponse::from(product))
        .with_message("Product attribute value removed successfully")
        .with_code("PRODUCT_ATTRIBUTE_VALUE_REMOVED");

    Ok(Json(response))
}
