use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::{features::inventory::domain::StockReservation, shared::pagination::PaginatedResult};

#[derive(Debug, Serialize)]
pub struct StockReservationResponse {
    pub id: Uuid,
    pub inventory_item_id: Uuid,
    pub warehouse_id: Uuid,
    pub reference_type: String,
    pub reference_id: Uuid,
    pub idempotency_key: Uuid,
    pub quantity: i64,
    pub fulfilled_quantity: i64,
    pub released_quantity: i64,
    pub expired_quantity: i64,
    pub remaining_quantity: i64,
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<StockReservation> for StockReservationResponse {
    fn from(value: StockReservation) -> Self {
        Self {
            id: value.id().value(),
            inventory_item_id: value.inventory_item_id().value(),
            warehouse_id: value.warehouse_id().value(),
            reference_type: value.reference_type().as_str().to_owned(),
            reference_id: value.reference_id(),
            idempotency_key: value.idempotency_key(),
            quantity: value.quantity(),
            fulfilled_quantity: value.fulfilled_quantity(),
            released_quantity: value.released_quantity(),
            expired_quantity: value.expired_quantity(),
            remaining_quantity: value.remaining_quantity(),
            status: value.status().as_str().to_owned(),
            expires_at: value.expires_at(),
            created_at: value.created_at(),
            updated_at: value.updated_at(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct StockReservationHistoryResponse {
    pub items: Vec<StockReservationResponse>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
}

impl From<PaginatedResult<StockReservation>> for StockReservationHistoryResponse {
    fn from(value: PaginatedResult<StockReservation>) -> Self {
        Self {
            items: value.items.into_iter().map(Into::into).collect(),
            total: value.total,
            page: value.page,
            per_page: value.per_page,
        }
    }
}
