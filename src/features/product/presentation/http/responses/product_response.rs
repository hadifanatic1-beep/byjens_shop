use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::features::product::domain::Product;

#[derive(Debug, Serialize)]
pub struct ProductResponse {
    pub id: Uuid,
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Product> for ProductResponse {
    fn from(product: Product) -> Self {
        Self {
            id: product.id().value(),
            title_fa: product.title_fa().as_str().to_owned(),
            title_en: product.title_en().as_str().to_owned(),
            slug: product.slug().as_str().to_owned(),
            description: product.description().map(str::to_owned),
            created_at: product.created_at(),
            updated_at: product.updated_at(),
        }
    }
}
