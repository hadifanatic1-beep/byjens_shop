use axum::{Json, extract::State};

use crate::{
    features::product::{
        application::ProductListFilter,
        presentation::{requests::ListProductsQuery, responses::ProductListResponse},
        state::ProductState,
    },
    shared::{
        http::{error::ApiError, extractors::ValidatedQuery, response::ApiResponse},
        kernel::CategoryId,
        pagination::Pagination,
    },
};

use super::load_attribute_details;

pub async fn list_products(
    State(state): State<ProductState>,
    ValidatedQuery(query): ValidatedQuery<ListProductsQuery>,
) -> Result<Json<ApiResponse<ProductListResponse>>, ApiError> {
    let filter = ProductListFilter {
        pagination: Pagination::new(query.page, query.per_page),
        category_id: query.category_id.map(CategoryId::from_uuid),
        search: query.search,
    };

    let result = state.list_products.execute(filter).await?;

    let details = load_attribute_details(&state, &result.items).await?;

    let response = ApiResponse::new(ProductListResponse::enriched(result, &details))
        .with_message("Products retrieved successfully")
        .with_code("PRODUCTS_RETRIEVED");

    Ok(Json(response))
}
