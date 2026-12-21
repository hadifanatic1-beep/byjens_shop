use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::use_cases::activate_attribute::ActivateAttributeCommand,
        domain::value_objects::AttributeId, state::AttributeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath},
};

pub async fn activate_attribute(
    State(state): State<AttributeState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    let command = ActivateAttributeCommand {
        attribute_id: AttributeId::from_uuid(id),
    };

    state.activate_attribute.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
