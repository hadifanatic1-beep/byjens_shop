use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::ArchiveProductTypeCommand, domain::ProductTypeId, state::ProductTypeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath},
};

pub async fn archive_product_type(
    State(state): State<ProductTypeState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    let command = ArchiveProductTypeCommand {
        product_type_id: ProductTypeId::from_uuid(id),
    };

    state.archive_product_type.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
