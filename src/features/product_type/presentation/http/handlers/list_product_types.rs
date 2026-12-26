use axum::{Json, extract::State};

use crate::{
    features::product_type::{
        application::dtos::ProductTypeListFilter,
        domain::ProductTypeStatus,
        presentation::http::{requests::ListProductTypesQuery, responses::ProductTypeListResponse},
        state::ProductTypeReaderState,
    },
    shared::{
        http::{error::ApiError, extractors::ValidatedQuery, response::ApiResponse},
        pagination::Pagination,
    },
};

pub async fn list_product_types(
    State(state): State<ProductTypeReaderState>,
    ValidatedQuery(query): ValidatedQuery<ListProductTypesQuery>,
) -> Result<Json<ApiResponse<ProductTypeListResponse>>, ApiError> {
    let status = query
        .status
        .as_deref()
        .map(|value| {
            ProductTypeStatus::parse(value).ok_or_else(|| {
                ApiError::unprocessable_entity(
                    "VALIDATION_ERROR",
                    format!("Invalid product type status: {value}"),
                )
            })
        })
        .transpose()?;

    let search = query
        .search
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());

    let filter = ProductTypeListFilter {
        search,
        status,
        pagination: Pagination::new(query.page, query.per_page),
    };

    let result = state.list_product_types.execute(filter).await?;

    let response = ApiResponse::new(ProductTypeListResponse::from(result))
        .with_message("Product types retrieved successfully")
        .with_code("PRODUCT_TYPES_RETRIEVED");

    Ok(Json(response))
}
