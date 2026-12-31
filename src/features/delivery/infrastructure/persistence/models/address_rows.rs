use chrono::{DateTime, Utc};
use diesel::prelude::*;
use uuid::Uuid;

#[derive(Debug, Queryable, Selectable)]
#[diesel(table_name = crate::schema::delivery_addresses)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct DeliveryAddressRow {
    pub id: Uuid,
    pub owner_user_id: Uuid,
    pub label: Option<String>,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub country_code: String,
    pub region: Option<String>,
    pub city: String,
    pub postal_code: Option<String>,
    pub address_line_1: String,
    pub address_line_2: Option<String>,
    pub latitude_e7: Option<i32>,
    pub longitude_e7: Option<i32>,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Insertable)]
#[diesel(table_name = crate::schema::delivery_addresses)]
pub struct NewDeliveryAddressRow {
    pub id: Uuid,
    pub owner_user_id: Uuid,
    pub label: Option<String>,
    pub recipient_name: String,
    pub recipient_phone: String,
    pub country_code: String,
    pub region: Option<String>,
    pub city: String,
    pub postal_code: Option<String>,
    pub address_line_1: String,
    pub address_line_2: Option<String>,
    pub latitude_e7: Option<i32>,
    pub longitude_e7: Option<i32>,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<&crate::features::delivery::domain::DeliveryAddress> for NewDeliveryAddressRow {
    fn from(address: &crate::features::delivery::domain::DeliveryAddress) -> Self {
        Self {
            id: address.id(),
            owner_user_id: address.owner_user_id(),
            label: address.label().map(str::to_owned),
            recipient_name: address.recipient_name().to_owned(),
            recipient_phone: address.recipient_phone().to_owned(),
            country_code: address.country_code().to_owned(),
            region: address.region().map(str::to_owned),
            city: address.city().to_owned(),
            postal_code: address.postal_code().map(str::to_owned),
            address_line_1: address.address_line_1().to_owned(),
            address_line_2: address.address_line_2().map(str::to_owned),
            latitude_e7: address.latitude_e7(),
            longitude_e7: address.longitude_e7(),
            is_default: address.is_default(),
            created_at: address.created_at(),
            updated_at: address.updated_at(),
        }
    }
}
