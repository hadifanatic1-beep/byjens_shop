use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product::{
        application::SetProductAttributeValueCommand,
        domain::ProductId,
        presentation::{requests::SetProductAttributeValueRequest, responses::ProductResponse},
        state::ProductState,
    },
    shared::{
        http::{
            error::ApiError,
            extractors::{ApiPath, ValidatedJson},
            response::ApiResponse,
        },
        kernel::{AttributeId, AttributeOptionId},
    },
};

use super::load_attribute_details;

pub async fn set_product_attribute_value(
    State(state): State<ProductState>,
    ApiPath((product_id, attribute_id)): ApiPath<(Uuid, Uuid)>,
    ValidatedJson(request): ValidatedJson<SetProductAttributeValueRequest>,
) -> Result<Json<ApiResponse<ProductResponse>>, ApiError> {
    let command = SetProductAttributeValueCommand {
        product_id: ProductId::from_uuid(product_id),
        attribute_id: AttributeId::from_uuid(attribute_id),
        option_id: request.option_id.map(AttributeOptionId::from_uuid),
        value: request.value,
    };

    let product = state.set_product_attribute_value.execute(command).await?;

    let details = load_attribute_details(&state, std::slice::from_ref(&product)).await?;

    let response = ApiResponse::new(ProductResponse::enriched(product, &details))
        .with_message("Product attribute value set successfully")
        .with_code("PRODUCT_ATTRIBUTE_VALUE_SET");

    Ok(Json(response))
}
