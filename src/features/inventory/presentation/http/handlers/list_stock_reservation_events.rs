use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::inventory::{
        domain::StockReservationId,
        presentation::http::{
            requests::PaginationQuery, responses::StockReservationEventsResponse,
        },
        state::InventoryReaderState,
    },
    shared::{
        http::{
            error::ApiError,
            extractors::{ApiPath, ValidatedQuery},
            response::ApiResponse,
        },
        pagination::Pagination,
    },
};

use super::list_stock_reservations::map_query_error;

pub async fn list_stock_reservation_events(
    State(state): State<InventoryReaderState>,
    ApiPath(reservation_id): ApiPath<Uuid>,
    ValidatedQuery(query): ValidatedQuery<PaginationQuery>,
) -> Result<Json<ApiResponse<StockReservationEventsResponse>>, ApiError> {
    let result = state
        .list_stock_reservation_events
        .execute(
            StockReservationId::from_uuid(reservation_id),
            Pagination::new(query.page, query.per_page),
        )
        .await
        .map_err(map_query_error)?;

    Ok(Json(
        ApiResponse::new(StockReservationEventsResponse::from(result))
            .with_message("Stock reservation events retrieved successfully")
            .with_code("STOCK_RESERVATION_EVENTS_RETRIEVED"),
    ))
}
