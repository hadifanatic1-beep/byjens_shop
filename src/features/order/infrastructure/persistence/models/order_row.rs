use chrono::{DateTime, Utc};
use diesel::{Insertable, Queryable, Selectable};
use uuid::Uuid;

use crate::schema::orders;

#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = orders)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct OrderRow {
    pub id: Uuid,
    pub number: String,
    pub buyer_user_id: Uuid,
    pub status: String,
    pub buyer_first_name: String,
    pub buyer_last_name: String,
    pub buyer_phone: String,
    pub buyer_email: Option<String>,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub shipping_country: String,
    pub shipping_region: Option<String>,
    pub shipping_city: String,
    pub shipping_postal_code: Option<String>,
    pub shipping_address_line_1: String,
    pub shipping_address_line_2: Option<String>,
    pub shipping_latitude_e7: Option<i32>,
    pub shipping_longitude_e7: Option<i32>,
    pub currency: String,
    pub subtotal_minor: i64,
    pub total_minor: i64,
    pub total_quantity: i64,
    pub reservation_expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Insertable)]
#[diesel(table_name = orders)]
pub struct NewOrderRow {
    pub id: Uuid,
    pub number: String,
    pub buyer_user_id: Uuid,
    pub status: String,
    pub buyer_first_name: String,
    pub buyer_last_name: String,
    pub buyer_phone: String,
    pub buyer_email: Option<String>,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub shipping_country: String,
    pub shipping_region: Option<String>,
    pub shipping_city: String,
    pub shipping_postal_code: Option<String>,
    pub shipping_address_line_1: String,
    pub shipping_address_line_2: Option<String>,
    pub shipping_latitude_e7: Option<i32>,
    pub shipping_longitude_e7: Option<i32>,
    pub currency: String,
    pub subtotal_minor: i64,
    pub total_minor: i64,
    pub total_quantity: i64,
    pub reservation_expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
