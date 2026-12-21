use axum::{Json, extract::State};

use crate::{
    features::attribute::{
        application::dtos::AttributeListFilter,
        domain::value_objects::{AttributeDataType, AttributeStatus},
        presentation::http::{requests::ListAttributesQuery, responses::AttributeListResponse},
        state::AttributeReaderState,
    },
    shared::{
        http::{error::ApiError, extractors::ValidatedQuery, response::ApiResponse},
        pagination::Pagination,
    },
};

pub async fn list_attributes(
    State(state): State<AttributeReaderState>,
    ValidatedQuery(query): ValidatedQuery<ListAttributesQuery>,
) -> Result<Json<ApiResponse<AttributeListResponse>>, ApiError> {
    let status = query
        .status
        .as_deref()
        .map(|value| {
            AttributeStatus::parse(value).ok_or_else(|| {
                ApiError::unprocessable_entity(
                    "VALIDATION_ERROR",
                    format!("Invalid attribute status: {value}"),
                )
            })
        })
        .transpose()?;

    let data_type = query
        .data_type
        .as_deref()
        .map(|value| {
            AttributeDataType::parse(value).ok_or_else(|| {
                ApiError::unprocessable_entity(
                    "VALIDATION_ERROR",
                    format!("Invalid attribute data type: {value}"),
                )
            })
        })
        .transpose()?;

    let search = query
        .search
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    let filter = AttributeListFilter {
        search,
        status,
        data_type,
        pagination: Pagination::new(query.page, query.per_page),
    };

    let result = state.list_attributes.execute(filter).await?;

    let response = ApiResponse::new(AttributeListResponse::from(result))
        .with_message("Attributes retrieved successfully")
        .with_code("ATTRIBUTES_RETRIEVED");

    Ok(Json(response))
}
