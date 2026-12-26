use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::AttachAttributeToProductTypeCommand, state::ProductTypeState,
    },
    shared::{
        http::{error::ApiError, extractors::ApiPath},
        kernel::{AttributeId, ProductTypeId},
    },
};

pub async fn attach_attribute_to_product_type(
    State(state): State<ProductTypeState>,
    ApiPath((product_type_id, attribute_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let command = AttachAttributeToProductTypeCommand {
        product_type_id: ProductTypeId::from_uuid(product_type_id),
        attribute_id: AttributeId::from_uuid(attribute_id),
    };

    state
        .attach_attribute_to_product_type
        .execute(command)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
