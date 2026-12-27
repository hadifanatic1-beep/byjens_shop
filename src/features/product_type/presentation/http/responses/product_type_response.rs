use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::features::product_type::domain::ProductType;

#[derive(Debug, Serialize)]
pub struct ProductTypeResponse {
    pub id: Uuid,
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub description: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ProductType> for ProductTypeResponse {
    fn from(product_type: ProductType) -> Self {
        Self {
            id: product_type.id().value(),
            code: product_type.code().as_str().to_owned(),
            title_fa: product_type.title_fa().as_str().to_owned(),
            title_en: product_type.title_en().as_str().to_owned(),
            description: product_type.description().map(str::to_owned),
            status: product_type.status().as_str().to_owned(),
            created_at: product_type.created_at(),
            updated_at: product_type.updated_at(),
        }
    }
}
