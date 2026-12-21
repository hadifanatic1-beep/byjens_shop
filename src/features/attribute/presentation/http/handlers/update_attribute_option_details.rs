use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::use_cases::update_attribute_option_details::UpdateAttributeOptionDetailsCommand,
        domain::value_objects::{AttributeId, AttributeOptionId},
        presentation::http::{
            requests::UpdateAttributeOptionDetailsRequest, responses::AttributeResponse,
        },
        state::AttributeState,
    },
    shared::http::{
        error::ApiError,
        extractors::{ApiPath, ValidatedJson},
        response::ApiResponse,
    },
};

pub async fn update_attribute_option_details(
    State(state): State<AttributeState>,
    ApiPath((id, option_id)): ApiPath<(Uuid, Uuid)>,
    ValidatedJson(request): ValidatedJson<UpdateAttributeOptionDetailsRequest>,
) -> Result<Json<ApiResponse<AttributeResponse>>, ApiError> {
    if request.title_fa.is_missing() && request.title_en.is_missing() {
        return Err(ApiError::unprocessable_entity(
            "VALIDATION_ERROR",
            "At least one field must be provided".to_owned(),
        ));
    }

    let attribute_id = AttributeId::from_uuid(id);

    let command = UpdateAttributeOptionDetailsCommand {
        attribute_id,
        option_id: AttributeOptionId::from_uuid(option_id),
        title_fa: request.title_fa.into_option(),
        title_en: request.title_en.into_option(),
    };

    state
        .update_attribute_option_details
        .execute(command)
        .await?;

    let attribute = state
        .get_attribute_by_id
        .execute(attribute_id)
        .await?
        .ok_or_else(|| ApiError::not_found("ATTRIBUTE_NOT_FOUND", "Attribute was not found"))?;

    let response = ApiResponse::new(AttributeResponse::from(attribute))
        .with_message("Attribute option updated successfully")
        .with_code("ATTRIBUTE_OPTION_UPDATED");

    Ok(Json(response))
}
