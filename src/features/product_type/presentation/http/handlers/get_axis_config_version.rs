use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::GetAxisConfigVersionCommand,
        domain::{AxisConfigVersionId, ProductTypeId},
        presentation::http::responses::AxisConfigResponse,
        state::ProductTypeReaderState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn get_axis_config_version(
    State(state): State<ProductTypeReaderState>,
    ApiPath((product_type_id, version_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<AxisConfigResponse>>, ApiError> {
    let command = GetAxisConfigVersionCommand {
        product_type_id: ProductTypeId::from_uuid(product_type_id),
        version_id: AxisConfigVersionId::from_uuid(version_id),
    };

    let version = state.get_axis_config_version.execute(command).await?;

    let response = ApiResponse::new(AxisConfigResponse::from(version))
        .with_message("Axis configuration version found successfully")
        .with_code("PRODUCT_TYPE_AXIS_CONFIG_FOUND");

    Ok(Json(response))
}
