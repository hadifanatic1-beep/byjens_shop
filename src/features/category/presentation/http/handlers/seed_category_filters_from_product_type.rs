use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::category::{domain::CategoryId, state::CategoryState},
    shared::http::{error::ApiError, extractors::ApiPath},
};

/// One-time convenience: copies the category's product type links
/// into its own filter configuration. Afterwards the configuration
/// is owned by the category and evolves independently.
pub async fn seed_category_filters_from_product_type(
    State(state): State<CategoryState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    let category_id = CategoryId::from_uuid(id);

    state
        .seed_category_filters_from_product_type
        .execute(category_id)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}
