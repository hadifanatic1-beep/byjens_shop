use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product_type::{
        domain::ProductTypeId,
        presentation::http::responses::AxisConfigVersionListResponse,
        state::ProductTypeReaderState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

pub async fn list_axis_config_versions(
    State(state): State<ProductTypeReaderState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<AxisConfigVersionListResponse>>, ApiError> {
    let product_type_id = ProductTypeId::from_uuid(id);

    let versions = state
        .list_axis_config_versions
        .execute(product_type_id)
        .await?;

    let response = ApiResponse::new(AxisConfigVersionListResponse::from(versions))
        .with_message("Axis configuration versions retrieved successfully")
        .with_code("PRODUCT_TYPE_AXIS_CONFIG_VERSIONS_RETRIEVED");

    Ok(Json(response))
}
