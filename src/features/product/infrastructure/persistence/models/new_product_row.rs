use chrono::{DateTime, Utc};
use diesel::Insertable;
use uuid::Uuid;

use crate::features::product::domain::Product;

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::products)]
pub struct NewProductRow {
    pub id: Uuid,
    pub title_fa: String,
    pub title_en: String,
    pub slug: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub price_minor: i64,
    pub currency: String,
    pub stock_quantity: i64,
    pub product_type_id: Uuid,
    pub axis_config_version_id: Uuid,
}

impl From<&Product> for NewProductRow {
    fn from(product: &Product) -> Self {
        Self {
            id: product.id().value(),
            title_fa: product.title_fa().as_str().to_owned(),
            title_en: product.title_en().as_str().to_owned(),
            slug: product.slug().as_str().to_owned(),
            description: product.description().map(str::to_owned),
            created_at: product.created_at(),
            updated_at: product.updated_at(),
            price_minor: product.price_minor(),
            currency: product.currency().to_owned(),
            stock_quantity: product.stock_quantity(),
            product_type_id: product.product_type_id().value(),
            axis_config_version_id: product.axis_config_version_id().value(),
        }
    }
}
