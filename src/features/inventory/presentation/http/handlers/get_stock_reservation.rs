use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::inventory::{
        domain::StockReservationId,
        presentation::http::responses::StockReservationResponse,
        state::InventoryReaderState,
    },
    shared::http::{error::ApiError, extractors::ApiPath, response::ApiResponse},
};

use super::list_stock_reservations::map_query_error;

pub async fn get_stock_reservation(
    State(state): State<InventoryReaderState>,
    ApiPath(reservation_id): ApiPath<Uuid>,
) -> Result<Json<ApiResponse<StockReservationResponse>>, ApiError> {
    let reservation = state
        .get_stock_reservation
        .execute(StockReservationId::from_uuid(reservation_id))
        .await
        .map_err(map_query_error)?;

    Ok(Json(
        ApiResponse::new(StockReservationResponse::from(reservation))
            .with_message("Stock reservation retrieved successfully")
            .with_code("STOCK_RESERVATION_RETRIEVED"),
    ))
}
