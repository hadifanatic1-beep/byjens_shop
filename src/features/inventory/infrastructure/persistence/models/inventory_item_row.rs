use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::inventory_items)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct InventoryItemRow {
    pub id: Uuid,
    pub sellable_item_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub status: String,
    pub lifecycle_revision: i16,
}
