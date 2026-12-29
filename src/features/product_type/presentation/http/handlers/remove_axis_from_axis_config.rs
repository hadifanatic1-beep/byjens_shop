use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::RemoveAxisFromAxisConfigCommand,
        domain::{AxisConfigVersionId, ProductTypeId},
        state::ProductTypeState,
    },
    shared::{
        http::{error::ApiError, extractors::ApiPath},
        kernel::AttributeId,
    },
};

pub async fn remove_axis_from_axis_config(
    State(state): State<ProductTypeState>,
    ApiPath((product_type_id, version_id, attribute_id)): ApiPath<(Uuid, Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let command = RemoveAxisFromAxisConfigCommand {
        product_type_id: ProductTypeId::from_uuid(product_type_id),
        version_id: AxisConfigVersionId::from_uuid(version_id),
        attribute_id: AttributeId::from_uuid(attribute_id),
    };

    state.remove_axis_from_axis_config.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
