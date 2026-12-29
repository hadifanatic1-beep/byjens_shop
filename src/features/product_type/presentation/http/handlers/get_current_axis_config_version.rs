use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product_type::{
        domain::ProductTypeId, presentation::http::responses::AxisConfigResponse,
        state::ProductTypeReaderState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn get_current_axis_config_version(
    State(state): State<ProductTypeReaderState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<AxisConfigResponse>>, ApiError> {
    let product_type_id = ProductTypeId::from_uuid(id);

    let current = state
        .get_current_axis_config_version
        .execute(product_type_id)
        .await?;

    let response = ApiResponse::new(AxisConfigResponse::from(current))
        .with_message("Current axis configuration version found successfully")
        .with_code("PRODUCT_TYPE_AXIS_CONFIG_CURRENT_FOUND");

    Ok(Json(response))
}
