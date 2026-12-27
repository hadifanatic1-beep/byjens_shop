use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::category::{
        domain::CategoryId, presentation::responses::CategoryAttributeResponse,
        state::CategoryState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

/// Lists the filterable attributes of a category from its explicit
/// filter configuration, in configured order. Only active attributes
/// (with active options) are returned; a category without configured
/// filters returns an empty list.
pub async fn get_category_attributes(
    State(state): State<CategoryState>,
    ApiPath(id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<Vec<CategoryAttributeResponse>>>, ApiError> {
    let category_id = CategoryId::from_uuid(id);

    let attributes = state.get_category_attributes.execute(category_id).await?;

    let response = ApiResponse::new(
        attributes
            .into_iter()
            .map(CategoryAttributeResponse::from)
            .collect(),
    )
    .with_message("Category attributes found successfully")
    .with_code("CATEGORY_ATTRIBUTES_FOUND");

    Ok(Json(response))
}
