use axum::{Json, extract::State};

use crate::{
    features::attribute::{
        domain::value_objects::AttributeCode, presentation::http::responses::AttributeResponse,
        state::AttributeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn get_attribute_by_code(
    State(state): State<AttributeState>,
    ApiPath(code): ApiPath<String>,
) -> Result<Json<ApiResponse<AttributeResponse>>, ApiError> {
    let code = AttributeCode::new(code)
        .map_err(|error| ApiError::unprocessable_entity("VALIDATION_ERROR", error.to_string()))?;

    let attribute = state.get_attribute_by_code.execute(code).await?;

    let response = ApiResponse::new(AttributeResponse::from(attribute))
        .with_message("Attribute retrieved successfully")
        .with_code("ATTRIBUTE_RETRIEVED");

    Ok(Json(response))
}
