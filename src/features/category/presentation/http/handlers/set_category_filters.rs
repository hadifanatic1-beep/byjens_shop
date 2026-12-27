use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::category::{
        application::SetCategoryFiltersCommand,
        domain::CategoryId,
        presentation::{requests::SetCategoryFiltersRequest, responses::CategoryAttributeResponse},
        state::CategoryState,
    },
    shared::{
        http::{
            error::ApiError,
            extractors::{ApiPath, ValidatedJson},
            response::ApiResponse,
        },
        kernel::AttributeId,
    },
};

/// Replaces the category's explicit filter configuration.
pub async fn set_category_filters(
    State(state): State<CategoryState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<SetCategoryFiltersRequest>,
) -> Result<Json<ApiResponse<Vec<CategoryAttributeResponse>>>, ApiError> {
    let command = SetCategoryFiltersCommand {
        category_id: CategoryId::from_uuid(id),
        attribute_ids: request
            .attribute_ids
            .into_iter()
            .map(AttributeId::from_uuid)
            .collect(),
    };

    let attributes = state.set_category_filters.execute(command).await?;

    let response = ApiResponse::new(
        attributes
            .into_iter()
            .map(CategoryAttributeResponse::from)
            .collect(),
    )
    .with_message("Category filters updated successfully")
    .with_code("CATEGORY_FILTERS_UPDATED");

    Ok(Json(response))
}
