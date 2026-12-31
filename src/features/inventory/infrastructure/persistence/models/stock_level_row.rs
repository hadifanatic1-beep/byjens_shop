use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = crate::schema::inventory_stock_levels)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct StockLevelRow {
    pub inventory_item_id: Uuid,
    pub warehouse_id: Uuid,
    pub on_hand_quantity: i64,
    pub reserved_quantity: i64,
    pub last_movement_sequence: i64,
    pub updated_at: DateTime<Utc>,
}
