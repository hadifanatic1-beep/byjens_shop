use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::inventory::{
        application::ports::StockReservationHistoryFilter,
        domain::ReservationReferenceType,
        presentation::http::{
            requests::PaginationQuery,
            responses::StockReservationHistoryResponse,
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

pub async fn list_stock_reservations_by_reference(
    State(state): State<InventoryReaderState>,
    ApiPath((reference_type, reference_id)): ApiPath<(String, Uuid)>,
    ValidatedQuery(query): ValidatedQuery<PaginationQuery>,
) -> Result<Json<ApiResponse<StockReservationHistoryResponse>>, ApiError> {
    let reference_type = ReservationReferenceType::new(reference_type).map_err(|error| {
        ApiError::unprocessable_entity("INVALID_RESERVATION_REFERENCE_TYPE", error.to_string())
    })?;

    let result = state
        .list_stock_reservations
        .execute(StockReservationHistoryFilter {
            inventory_item_id: None,
            warehouse_id: None,
            reference_type: Some(reference_type),
            reference_id: Some(reference_id),
            status: None,
            expires_from: None,
            expires_to: None,
            pagination: Pagination::new(query.page, query.per_page),
        })
        .await
        .map_err(map_query_error)?;

    Ok(Json(
        ApiResponse::new(StockReservationHistoryResponse::from(result))
            .with_message("Reservations for external reference retrieved successfully")
            .with_code("STOCK_RESERVATIONS_BY_REFERENCE_RETRIEVED"),
    ))
}
