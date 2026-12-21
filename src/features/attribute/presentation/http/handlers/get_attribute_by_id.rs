use axum::{
    Json,
    extract::{Path, State},
};
use uuid::Uuid;

use crate::{
    features::attribute::{
        domain::value_objects::AttributeId, presentation::http::responses::AttributeResponse,
        state::AttributeState,
    },
    shared::http::{error::ApiError, response::ApiResponse},
};

pub async fn get_attribute_by_id(
    State(state): State<AttributeState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<AttributeResponse>>, ApiError> {
    let attribute = state
        .get_attribute_by_id
        .execute(AttributeId::from_uuid(id))
        .await?
        .ok_or_else(|| ApiError::not_found("ATTRIBUTE_NOT_FOUND", "Attribute was not found"))?;

    let response = ApiResponse::new(AttributeResponse::from(attribute))
        .with_message("Attribute retrieved successfully")
        .with_code("ATTRIBUTE_RETRIEVED");

    Ok(Json(response))
}
