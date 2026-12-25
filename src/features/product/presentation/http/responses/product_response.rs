use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::features::product::{
    domain::Product,
    presentation::responses::{ProductAttributeValueResponse, ProductImageResponse},
};

#[derive(Debug, Serialize)]
pub struct ProductResponse {
    pub id: Uuid,
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub category_id: Option<Uuid>,
    pub price_minor: i64,
    pub currency: String,
    pub stock_quantity: i64,
    pub images: Vec<ProductImageResponse>,
    pub attribute_values: Vec<ProductAttributeValueResponse>,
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
            category_id: product.category_id().map(|id| id.value()),
            price_minor: product.price_minor(),
            currency: product.currency().to_owned(),
            stock_quantity: product.stock_quantity(),
            images: product
                .images()
                .iter()
                .map(ProductImageResponse::from)
                .collect(),
            attribute_values: product
                .attribute_values()
                .iter()
                .map(ProductAttributeValueResponse::from)
                .collect(),
            created_at: product.created_at(),
            updated_at: product.updated_at(),
        }
    }
}
