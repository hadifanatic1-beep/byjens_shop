use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::attribute::{
        application::use_cases::add_attribute_option::{
            AddAttributeOptionCommand, AttributeOptionInput,
        },
        domain::value_objects::AttributeId,
        presentation::http::{requests::AddAttributeOptionRequest, responses::AttributeResponse},
        state::AttributeState,
    },
    shared::http::{
        error::ApiError,
        extractors::{ApiPath, ValidatedJson},
        response::ApiResponse,
    },
};

pub async fn add_attribute_option(
    State(state): State<AttributeState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<AddAttributeOptionRequest>,
) -> Result<(StatusCode, Json<ApiResponse<AttributeResponse>>), ApiError> {
    let attribute_id = AttributeId::from_uuid(id);

    let option = AttributeOptionInput {
        code: request.code,
        title_fa: request.title_fa,
        title_en: request.title_en,
    };

    let command = AddAttributeOptionCommand {
        attribute_id,
        option,
    };

    state.add_attribute_option.execute(command).await?;

    let attribute = state
        .get_attribute_by_id
        .execute(attribute_id)
        .await?
        .ok_or_else(|| ApiError::not_found("ATTRIBUTE_NOT_FOUND", "Attribute was not found"))?;

    let response = ApiResponse::new(AttributeResponse::from(attribute))
        .with_message("Attribute option added successfully")
        .with_code("ATTRIBUTE_OPTION_ADDED");

    Ok((StatusCode::CREATED, Json(response)))
}
