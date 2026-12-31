use diesel::{Insertable, Queryable, Selectable};
use uuid::Uuid;

use crate::schema::order_items;

#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = order_items)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct OrderItemRow {
    pub id: Uuid,
    pub order_id: Uuid,
    pub product_id: Uuid,
    pub variant_id: Option<Uuid>,
    pub sku_snapshot: Option<String>,
    pub title_snapshot: String,
    pub quantity: i64,
    pub fulfilled_quantity: i64,
    pub unit_price_minor: i64,
    pub line_total_minor: i64,
}

#[derive(Debug, Insertable)]
#[diesel(table_name = order_items)]
pub struct NewOrderItemRow {
    pub id: Uuid,
    pub order_id: Uuid,
    pub product_id: Uuid,
    pub variant_id: Option<Uuid>,
    pub sku_snapshot: Option<String>,
    pub title_snapshot: String,
    pub quantity: i64,
    pub fulfilled_quantity: i64,
    pub unit_price_minor: i64,
    pub line_total_minor: i64,
}
