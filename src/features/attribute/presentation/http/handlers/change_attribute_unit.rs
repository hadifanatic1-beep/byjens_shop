use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::use_cases::change_attribute_unit::ChangeAttributeUnitCommand,
        domain::value_objects::AttributeId,
        presentation::http::{requests::ChangeAttributeUnitRequest, responses::AttributeResponse},
        state::AttributeState,
    },
    shared::http::{
        error::ApiError,
        extractors::{ApiPath, ValidatedJson},
        response::ApiResponse,
    },
};

pub async fn change_attribute_unit(
    State(state): State<AttributeState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<ChangeAttributeUnitRequest>,
) -> Result<Json<ApiResponse<AttributeResponse>>, ApiError> {
    let attribute_id = AttributeId::from_uuid(id);

    let command = ChangeAttributeUnitCommand {
        id: attribute_id,
        unit: request.unit.into_option(),
    };

    state.change_attribute_unit.execute(command).await?;
    let attribute = state
        .get_attribute_by_id
        .execute(attribute_id)
        .await?
        .ok_or_else(|| ApiError::not_found("ATTRIBUTE_NOT_FOUND", "Attribute was not found"))?;

    let response = ApiResponse::new(AttributeResponse::from(attribute))
        .with_message("Attribute unit changed successfully")
        .with_code("ATTRIBUTE_UNIT_CHANGED");

    Ok(Json(response))
}
