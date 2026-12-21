use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::use_cases::archive_attribute::ArchiveAttributeCommand,
        domain::value_objects::AttributeId, state::AttributeState,
    },
    shared::http::error::ApiError,
};

pub async fn archive_attribute(
    State(state): State<AttributeState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let command = ArchiveAttributeCommand {
        attribute_id: AttributeId::from_uuid(id),
    };

    state.archive_attribute.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
