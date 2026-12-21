use axum::{Json, extract::State};
use serde::Deserialize;

use crate::{
    features::product::{presentation::responses::ProductListResponse, state::ProductState},
    shared::{
        http::{error::ApiError, response::ApiResponse},
        pagination::Pagination,
    },
};

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ListProductsQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub async fn list_products(
    State(state): State<ProductState>,
    axum::extract::Query(query): axum::extract::Query<ListProductsQuery>,
) -> Result<Json<ApiResponse<ProductListResponse>>, ApiError> {
    let pagination = Pagination::new(query.page, query.per_page);

    let result = state.list_products.execute(pagination).await?;

    let response = ApiResponse::new(ProductListResponse::from(result))
        .with_message("Products retrieved successfully")
        .with_code("PRODUCTS_RETRIEVED");

    Ok(Json(response))
}
