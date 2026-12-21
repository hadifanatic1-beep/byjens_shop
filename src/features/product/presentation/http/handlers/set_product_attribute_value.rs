use axum::{
    Json,
    extract::{Path, State},
};
use garde::Validate;
use uuid::Uuid;

use crate::{
    features::{
        attribute::domain::{AttributeId, AttributeOptionId},
        product::{
            application::SetProductAttributeValueCommand,
            domain::ProductId,
            presentation::{requests::SetProductAttributeValueRequest, responses::ProductResponse},
            state::ProductState,
        },
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn set_product_attribute_value(
    State(state): State<ProductState>,
    Path((product_id, attribute_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<SetProductAttributeValueRequest>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    request
        .validate()
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    // Exactly one of option_id / value must be provided. This is checked
    // here (and again in the use case) so malformed bodies are rejected
    // before any database work instead of surfacing as a misleading
    // product-not-found error.
    if request.option_id.is_some() == request.value.is_some() {
        return Err(ApiError::unprocessable_entity(
            "ATTRIBUTE_VALUE_INVALID",
            "Exactly one of option_id or value must be provided",
        ));
    }

    let command = SetProductAttributeValueCommand {
        product_id: ProductId::from_uuid(product_id),
        attribute_id: AttributeId::from_uuid(attribute_id),
        option_id: request.option_id.map(AttributeOptionId::from_uuid),
        value: request.value,
    };

    let product = state.set_product_attribute_value.execute(command).await?;

    let response = ApiResponse::new(ProductResponse::from(product))
        .with_message("Product attribute value set successfully")
        .with_code("PRODUCT_ATTRIBUTE_VALUE_SET");

    Ok(Json(response))
}
