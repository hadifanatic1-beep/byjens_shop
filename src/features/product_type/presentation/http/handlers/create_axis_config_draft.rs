use axum::{Json, extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::CreateAxisConfigDraftCommand,
        domain::ProductTypeId,
        presentation::http::responses::AxisConfigResponse,
        state::ProductTypeState,
    },
    shared::{
        http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
    },
};

pub async fn create_axis_config_draft(
    State(state): State<ProductTypeState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<(StatusCode, Json<ApiResponse<AxisConfigResponse>>), ApiError> {
    let command = CreateAxisConfigDraftCommand {
        product_type_id: ProductTypeId::from_uuid(id),
    };

    let draft = state.create_axis_config_draft.execute(command).await?;

    let response = ApiResponse::new(AxisConfigResponse::from(draft))
        .with_message("Axis configuration draft created successfully")
        .with_code("PRODUCT_TYPE_AXIS_CONFIG_DRAFT_CREATED");

    Ok((StatusCode::CREATED, Json(response)))
}
