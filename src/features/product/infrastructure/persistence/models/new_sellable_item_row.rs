use chrono::{DateTime, Utc};
use diesel::Insertable;
use uuid::Uuid;

use crate::features::product::domain::SellableItem;

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::sellable_items)]
pub struct NewSellableItemRow {
    pub id: Uuid,
    pub product_id: Option<Uuid>,
    pub product_variant_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

impl From<&SellableItem> for NewSellableItemRow {
    fn from(item: &SellableItem) -> Self {
        Self {
            id: item.id().value(),
            product_id: item.product_id().map(|id| id.value()),
            product_variant_id: item.product_variant_id().map(|id| id.value()),
            created_at: item.created_at(),
        }
    }
}
