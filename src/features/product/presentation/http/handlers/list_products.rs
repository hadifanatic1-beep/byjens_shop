use axum::{Json, extract::State};

use crate::{
    features::product::{
        presentation::{requests::ListProductsQuery, responses::ProductListResponse},
        state::ProductState,
    },
    shared::{
        http::{error::ApiError, extractors::ValidatedQuery, response::ApiResponse},
        pagination::Pagination,
    },
};

pub async fn list_products(
    State(state): State<ProductState>,
    ValidatedQuery(query): ValidatedQuery<ListProductsQuery>,
) -> Result<Json<ApiResponse<ProductListResponse>>, ApiError> {
    let pagination = Pagination::new(query.page, query.per_page);

    let result = state.list_products.execute(pagination).await?;

    let response = ApiResponse::new(ProductListResponse::from(result))
        .with_message("Products retrieved successfully")
        .with_code("PRODUCTS_RETRIEVED");

    Ok(Json(response))
}
