use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::AddAxisToAxisConfigCommand,
        domain::{AxisConfigVersionId, ProductTypeId},
        presentation::http::requests::AddAxisToAxisConfigRequest,
        state::ProductTypeState,
    },
    shared::{
        http::{
            error::ApiError,
            extractors::{ApiPath, ValidatedJson},
        },
        kernel::AttributeId,
    },
};

pub async fn add_axis_to_axis_config(
    State(state): State<ProductTypeState>,
    ApiPath((product_type_id, version_id)): ApiPath<(Uuid, Uuid)>,
    ValidatedJson(request): ValidatedJson<AddAxisToAxisConfigRequest>,
) -> Result<StatusCode, ApiError> {
    let command = AddAxisToAxisConfigCommand {
        product_type_id: ProductTypeId::from_uuid(product_type_id),
        version_id: AxisConfigVersionId::from_uuid(version_id),
        attribute_id: AttributeId::from_uuid(request.attribute_id),
    };

    state.add_axis_to_axis_config.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
