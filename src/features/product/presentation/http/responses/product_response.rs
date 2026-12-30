use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::features::product::{
    application::ProductDetails,
    presentation::responses::{
        ProductAttributeResponse, ProductImageResponse, ProductVariantResponse,
    },
};

#[derive(Debug, Serialize)]
pub struct ProductResponse {
    pub id: Uuid,
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub category_ids: Vec<Uuid>,
    pub product_type_id: Uuid,
    /// The exact sealed axis configuration version the product was
    /// created against. Fixed at creation; later publications of the
    /// product type never change it.
    pub axis_config_version_id: Uuid,
    pub price_minor: i64,
    pub currency: String,
    pub stock_quantity: i64,
    pub images: Vec<ProductImageResponse>,
    pub attributes: Vec<ProductAttributeResponse>,
    /// Authoritative mode carried by the application DTO:
    /// "simple" when the product has no variants, "variable"
    /// otherwise. In a degraded mutation response `variants`
    /// may be empty while mode is still "variable" (the
    /// embedded list failed to load after commit); mode is the
    /// truthful field, the embedded list is best-effort there.
    pub mode: String,
    pub variants: Vec<ProductVariantResponse>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ProductDetails> for ProductResponse {
    fn from(product: ProductDetails) -> Self {
        Self {
            id: product.id.value(),
            title_fa: product.title_fa.as_str().to_owned(),
            title_en: product.title_en.as_str().to_owned(),
            slug: product.slug.as_str().to_owned(),
            description: product.description.clone(),
            category_ids: product.category_ids.iter().map(|id| id.value()).collect(),
            product_type_id: product.product_type_id.value(),
            axis_config_version_id: product.axis_config_version_id.value(),
            price_minor: product.price_minor,
            currency: product.currency.clone(),
            stock_quantity: product.stock_quantity,
            images: product
                .images
                .iter()
                .map(ProductImageResponse::from)
                .collect(),
            attributes: product
                .attributes
                .iter()
                .map(ProductAttributeResponse::from)
                .collect(),
            mode: product.mode.as_str().to_owned(),
            variants: product
                .variants
                .into_iter()
                .map(ProductVariantResponse::from)
                .collect(),
            created_at: product.created_at,
            updated_at: product.updated_at,
        }
    }
}
