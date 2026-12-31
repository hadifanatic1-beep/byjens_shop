use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::{features::inventory::domain::StockMovement, shared::pagination::PaginatedResult};

#[derive(Debug, Serialize)]
pub struct StockMovementHistoryItemResponse {
    pub id: Uuid,
    pub inventory_item_id: Uuid,
    pub warehouse_id: Uuid,
    pub sequence: i64,
    pub movement_type: String,
    pub quantity_delta: i64,
    pub quantity_before: i64,
    pub quantity_after: i64,
    pub reason_code: Option<String>,
    pub idempotency_key: Uuid,
    pub source_type: Option<String>,
    pub source_id: Option<Uuid>,
    pub recorded_at: DateTime<Utc>,
}

impl From<StockMovement> for StockMovementHistoryItemResponse {
    fn from(movement: StockMovement) -> Self {
        Self {
            id: movement.id().value(),
            inventory_item_id: movement.inventory_item_id().value(),
            warehouse_id: movement.warehouse_id().value(),
            sequence: movement.sequence(),
            movement_type: movement.movement_type().as_str().to_owned(),
            quantity_delta: movement.quantity_delta(),
            quantity_before: movement.quantity_before(),
            quantity_after: movement.quantity_after(),
            reason_code: movement
                .reason_code()
                .map(|value| value.as_str().to_owned()),
            idempotency_key: movement.idempotency_key(),
            source_type: movement
                .source()
                .map(|source| source.source_type().as_str().to_owned()),
            source_id: movement.source().map(|source| source.source_id()),
            recorded_at: movement.recorded_at(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct StockMovementHistoryResponse {
    pub items: Vec<StockMovementHistoryItemResponse>,
    pub total: u64,
    pub page: u32,
    pub per_page: u32,
}

impl From<PaginatedResult<StockMovement>> for StockMovementHistoryResponse {
    fn from(result: PaginatedResult<StockMovement>) -> Self {
        Self {
            items: result
                .items
                .into_iter()
                .map(StockMovementHistoryItemResponse::from)
                .collect(),
            total: result.total,
            page: result.page,
            per_page: result.per_page,
        }
    }
}
