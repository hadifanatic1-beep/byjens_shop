use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    features::inventory::application::ports::StockReservationEvent,
    shared::pagination::PaginatedResult,
};

#[derive(Debug, Serialize)]
pub struct StockReservationEventResponse {
    pub id: Uuid,
    pub reservation_id: Uuid,
    pub sequence: i64,
    pub event_type: String,
    pub quantity: i64,
    pub remaining_quantity: i64,
    pub idempotency_key: Uuid,
    pub occurred_at: DateTime<Utc>,
}

impl From<StockReservationEvent> for StockReservationEventResponse {
    fn from(value: StockReservationEvent) -> Self {
        Self {
            id: value.id,
            reservation_id: value.reservation_id.value(),
            sequence: value.sequence,
            event_type: value.event_type,
            quantity: value.quantity,
            remaining_quantity: value.remaining_quantity,
            idempotency_key: value.idempotency_key,
            occurred_at: value.occurred_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct StockReservationEventsResponse {
    pub items: Vec<StockReservationEventResponse>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
}

impl From<PaginatedResult<StockReservationEvent>> for StockReservationEventsResponse {
    fn from(value: PaginatedResult<StockReservationEvent>) -> Self {
        Self {
            items: value.items.into_iter().map(Into::into).collect(),
            total: value.total,
            page: value.page,
            per_page: value.per_page,
        }
    }
}
