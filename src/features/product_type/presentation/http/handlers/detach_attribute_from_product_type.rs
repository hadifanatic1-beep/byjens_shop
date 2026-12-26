use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::DetachAttributeFromProductTypeCommand, state::ProductTypeState,
    },
    shared::{
        http::{error::ApiError, extractors::ApiPath},
        kernel::{AttributeId, ProductTypeId},
    },
};

pub async fn detach_attribute_from_product_type(
    State(state): State<ProductTypeState>,
    ApiPath((product_type_id, attribute_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let command = DetachAttributeFromProductTypeCommand {
        product_type_id: ProductTypeId::from_uuid(product_type_id),
        attribute_id: AttributeId::from_uuid(attribute_id),
    };

    state
        .detach_attribute_from_product_type
        .execute(command)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
