use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::AttachAttributeToProductTypeCommand,
        presentation::http::requests::AttachAttributeToProductTypeRequest,
        state::ProductTypeState,
    },
    shared::{
        http::{error::ApiError, extractors::ApiPath},
        kernel::{AttributeId, ProductTypeId},
    },
};

pub async fn attach_attribute_to_product_type(
    State(state): State<ProductTypeState>,
    ApiPath((product_type_id, attribute_id)): ApiPath<(Uuid, Uuid)>,
    body: Option<Json<AttachAttributeToProductTypeRequest>>,
) -> Result<StatusCode, ApiError> {
    let (is_required, is_variant_axis) = body
        .map(|Json(request)| {
            (
                request.is_required.unwrap_or(false),
                request.is_variant_axis.unwrap_or(false),
            )
        })
        .unwrap_or((false, false));

    let command = AttachAttributeToProductTypeCommand {
        product_type_id: ProductTypeId::from_uuid(product_type_id),
        attribute_id: AttributeId::from_uuid(attribute_id),
        is_required,
        is_variant_axis,
    };

    state
        .attach_attribute_to_product_type
        .execute(command)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
