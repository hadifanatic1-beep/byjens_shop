use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::ActivateProductTypeCommand, domain::ProductTypeId, state::ProductTypeState,
    },
    shared::http::{error::ApiError, extractors::ApiPath},
};

pub async fn activate_product_type(
    State(state): State<ProductTypeState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    let command = ActivateProductTypeCommand {
        product_type_id: ProductTypeId::from_uuid(id),
    };

    state.activate_product_type.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
