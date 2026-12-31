use axum::{Json, extract::State};
use chrono::Utc;
use serde::Serialize;

use crate::{
    features::inventory::{
        application::ExpireDueStockReservationsRequest,
        presentation::http::requests::ExpireDueReservationsQuery,
        state::InventoryWriterState,
    },
    shared::http::{error::ApiError, extractors::ValidatedQuery, response::ApiResponse},
};

#[derive(Debug, Serialize)]
pub struct ExpireDueReservationsResponse {
    pub expired_count: u64,
}

pub async fn expire_due_reservations(
    State(state): State<InventoryWriterState>,
    ValidatedQuery(query): ValidatedQuery<ExpireDueReservationsQuery>,
) -> Result<Json<ApiResponse<ExpireDueReservationsResponse>>, ApiError> {
    let result = state
        .expire_due_stock_reservations
        .execute(ExpireDueStockReservationsRequest {
            now: Utc::now(),
            limit: query.limit.unwrap_or(100),
        })
        .await
        .map_err(|error| {
            ApiError::internal_server_error().with_internal_detail(error.to_string())
        })?;

    Ok(Json(
        ApiResponse::new(ExpireDueReservationsResponse {
            expired_count: result.expired_count,
        })
        .with_message("Due stock reservations processed successfully")
        .with_code("STOCK_RESERVATIONS_EXPIRY_PROCESSED"),
    ))
}
