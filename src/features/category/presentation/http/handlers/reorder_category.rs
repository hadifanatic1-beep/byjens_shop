use axum::{extract::State, http::StatusCode};
use uuid::Uuid;

use crate::{
    features::category::{
        application::ReorderCategoryCommand, domain::CategoryId,
        presentation::requests::ReorderCategoryRequest, state::CategoryState,
    },
    shared::http::{
        error::ApiError,
        extractors::{ApiPath, ValidatedJson},
    },
};

pub async fn reorder_category(
    State(state): State<CategoryState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<ReorderCategoryRequest>,
) -> Result<StatusCode, ApiError> {
    let command = ReorderCategoryCommand {
        id: CategoryId::from_uuid(id),
        new_sort: request.new_sort,
    };

    state.reorder_category.execute(command).await?;

    Ok(StatusCode::NO_CONTENT)
}
