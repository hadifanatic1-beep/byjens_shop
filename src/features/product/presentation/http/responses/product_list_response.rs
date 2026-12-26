use std::collections::HashMap;

use serde::Serialize;

use crate::{
    features::product::{
        application::ports::AttributeCatalogDetails, domain::Product,
    },
    shared::{kernel::AttributeId, pagination::PaginatedResult},
};

use super::ProductResponse;

#[derive(Debug, Serialize)]
pub struct ProductListResponse {
    pub items: Vec<ProductResponse>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
}

impl ProductListResponse {
    pub fn enriched(
        result: PaginatedResult<Product>,
        attribute_details: &HashMap<AttributeId, AttributeCatalogDetails>,
    ) -> Self {
        Self {
            items: result
                .items
                .into_iter()
                .map(|product| ProductResponse::enriched(product, attribute_details))
                .collect(),
            total: result.total,
            page: result.page,
            per_page: result.per_page,
        }
    }
}

impl From<PaginatedResult<Product>> for ProductListResponse {
    fn from(result: PaginatedResult<Product>) -> Self {
        Self::enriched(result, &HashMap::new())
    }
}
