use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::SealAxisConfigVersionCommand,
        domain::{AxisConfigVersionId, ProductTypeId},
        presentation::http::responses::AxisConfigResponse,
        state::ProductTypeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn seal_axis_config_version(
    State(state): State<ProductTypeState>,
    ApiPath((product_type_id, version_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<Json<ApiResponse<AxisConfigResponse>>, ApiError> {
    let command = SealAxisConfigVersionCommand {
        product_type_id: ProductTypeId::from_uuid(product_type_id),
        version_id: AxisConfigVersionId::from_uuid(version_id),
    };

    let sealed = state.seal_axis_config_version.execute(command).await?;

    let response = ApiResponse::new(AxisConfigResponse::from(sealed))
        .with_message("Axis configuration version sealed successfully")
        .with_code("PRODUCT_TYPE_AXIS_CONFIG_SEALED");

    Ok(Json(response))
}
