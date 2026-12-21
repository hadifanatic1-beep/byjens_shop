use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::use_cases::reorder_attribute_options::ReorderAttributeOptionsCommand,
        domain::value_objects::{AttributeId, AttributeOptionId},
        presentation::http::{
            requests::ReorderAttributeOptionsRequest, responses::AttributeResponse,
        },
        state::AttributeState,
    },
    shared::http::{
        error::ApiError,
        extractors::{ApiPath, ValidatedJson},
        response::ApiResponse,
    },
};

pub async fn reorder_attribute_options(
    State(state): State<AttributeState>,
    ApiPath((id, option_id)): ApiPath<(Uuid, Uuid)>,
    ValidatedJson(request): ValidatedJson<ReorderAttributeOptionsRequest>,
) -> Result<Json<ApiResponse<AttributeResponse>>, ApiError> {
    let attribute_id = AttributeId::from_uuid(id);

    let command = ReorderAttributeOptionsCommand {
        attribute_id,
        option_id: AttributeOptionId::from_uuid(option_id),
        new_position: request.new_position,
    };

    state.reorder_attribute_options.execute(command).await?;

    let attribute = state
        .get_attribute_by_id
        .execute(attribute_id)
        .await?
        .ok_or_else(|| ApiError::not_found("ATTRIBUTE_NOT_FOUND", "Attribute was not found"))?;

    let response = ApiResponse::new(AttributeResponse::from(attribute))
        .with_message("Attribute option moved successfully")
        .with_code("ATTRIBUTE_OPTION_MOVED");

    Ok(Json(response))
}
