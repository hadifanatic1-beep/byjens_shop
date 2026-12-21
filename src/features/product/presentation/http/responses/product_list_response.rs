use serde::Serialize;

use crate::{features::product::domain::Product, shared::pagination::PaginatedResult};

use super::ProductResponse;

#[derive(Debug, Serialize)]
pub struct ProductListResponse {
    pub items: Vec<ProductResponse>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
}

impl From<PaginatedResult<Product>> for ProductListResponse {
    fn from(result: PaginatedResult<Product>) -> Self {
        Self {
            items: result
                .items
                .into_iter()
                .map(ProductResponse::from)
                .collect(),
            total: result.total,
            page: result.page,
            per_page: result.per_page,
        }
    }
}
