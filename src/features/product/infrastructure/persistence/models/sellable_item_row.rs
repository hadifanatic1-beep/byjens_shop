use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::sellable_items)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct SellableItemRow {
    pub id: Uuid,
    pub product_id: Option<Uuid>,
    pub product_variant_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}
