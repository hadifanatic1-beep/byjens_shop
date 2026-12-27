use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::category::{
        application::RemoveCategoryFilterCommand,
        domain::CategoryId,
        state::CategoryState,
    },
    shared::{
        http::{error::ApiError, extractors::ApiPath},
        kernel::AttributeId,
    },
};

/// Removes one attribute from the category's filter configuration.
pub async fn remove_category_filter(
    State(state): State<CategoryState>,
    ApiPath((id, attribute_id)): ApiPath<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let command = RemoveCategoryFilterCommand {
        category_id: CategoryId::from_uuid(id),
        attribute_id: AttributeId::from_uuid(attribute_id),
    };

    state.remove_category_filter.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
