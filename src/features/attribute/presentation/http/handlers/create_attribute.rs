use axum::{Json, extract::State, http::StatusCode};

use crate::{
    features::attribute::{
        application::use_cases::create_attribute::CreateAttributeCommand,
        domain::value_objects::AttributeDataType,
        presentation::http::{requests::CreateAttributeRequest, responses::AttributeResponse},
        state::AttributeState,
    },
    shared::http::{error::ApiError, extractors::ValidatedJson, response::ApiResponse},
};

pub async fn create_attribute(
    State(state): State<AttributeState>,
    ValidatedJson(request): ValidatedJson<CreateAttributeRequest>,
) -> Result<(StatusCode, Json<ApiResponse<AttributeResponse>>), ApiError> {
    let data_type = AttributeDataType::parse(&request.data_type).ok_or_else(|| {
        ApiError::unprocessable_entity(
            "VALIDATION_ERROR",
            format!("Invalid attribute data type: {}", request.data_type),
        )
    })?;

    let command = CreateAttributeCommand {
        code: request.code,
        title_fa: request.title_fa,
        title_en: request.title_en,
        description: request.description.into_option(),
        data_type,
        unit: request.unit.into_option(),
    };

    let id = state.create_attribute.execute(command).await?;
    let attribute = state
        .get_attribute_by_id
        .execute(id)
        .await?
        .ok_or_else(|| ApiError::not_found("ATTRIBUTE_NOT_FOUND", "Attribute was not found"))?;

    let response = ApiResponse::new(AttributeResponse::from(attribute))
        .with_message("Attribute created successfully")
        .with_code("ATTRIBUTE_CREATED");

    Ok((StatusCode::CREATED, Json(response)))
}
