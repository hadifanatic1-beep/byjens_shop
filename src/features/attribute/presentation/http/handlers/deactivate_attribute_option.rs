use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::use_cases::deactivate_attribute_option::DeactivateAttributeOptionCommand,
        domain::value_objects::{AttributeId, AttributeOptionId},
        state::AttributeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath},
};

pub async fn deactivate_attribute_option(
    State(state): State<AttributeState>,
    ApiPath((id, option_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let command = DeactivateAttributeOptionCommand {
        attribute_id: AttributeId::from_uuid(id),
        option_id: AttributeOptionId::from_uuid(option_id),
    };

    state.deactivate_attribute_option.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
