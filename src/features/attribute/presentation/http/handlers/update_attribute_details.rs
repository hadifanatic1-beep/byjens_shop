use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::use_cases::update_attribute_details::UpdateAttributeDetailsCommand,
        domain::value_objects::AttributeId,
        presentation::http::{
            requests::UpdateAttributeDetailsRequest, responses::AttributeResponse,
        },
        state::AttributeState,
    },
    shared::{
        http::{
            error::ApiError,
            extractors::{ApiPath, ValidatedJson},
            response::ApiResponse,
        },
        patch::FieldPatch,
    },
};

pub async fn update_attribute_details(
    State(state): State<AttributeState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<UpdateAttributeDetailsRequest>,
) -> Result<Json<ApiResponse<AttributeResponse>>, ApiError> {
    if request.title_fa.is_missing()
        && request.title_en.is_missing()
        && request.description.is_missing()
    {
        return Err(ApiError::unprocessable_entity(
            "VALIDATION_ERROR",
            "At least one field must be provided".to_owned(),
        ));
    }

    let attribute_id = AttributeId::from_uuid(id);

    let command = UpdateAttributeDetailsCommand {
        id: attribute_id,
        title_fa: request.title_fa.into_option(),
        title_en: request.title_en.into_option(),
        description: FieldPatch::from(request.description),
    };

    state.update_attribute_details.execute(command).await?;
    let attribute = state
        .get_attribute_by_id
        .execute(attribute_id)
        .await?
        .ok_or_else(|| ApiError::not_found("ATTRIBUTE_NOT_FOUND", "Attribute was not found"))?;

    let response = ApiResponse::new(AttributeResponse::from(attribute))
        .with_message("Attribute details updated successfully")
        .with_code("ATTRIBUTE_DETAILS_UPDATED");

    Ok(Json(response))
}
