use axum::{Json, extract::State};

use crate::{
    features::inventory::{
        application::ports::StockReservationHistoryFilter,
        domain::{InventoryItemId, ReservationReferenceType, StockReservationStatus, WarehouseId},
        presentation::http::{
            requests::ListStockReservationsQuery,
            responses::StockReservationHistoryResponse,
        },
        state::InventoryReaderState,
    },
    shared::{
        http::{error::ApiError, extractors::ValidatedQuery, response::ApiResponse},
        pagination::Pagination,
    },
};

pub async fn list_stock_reservations(
    State(state): State<InventoryReaderState>,
    ValidatedQuery(query): ValidatedQuery<ListStockReservationsQuery>,
) -> Result<Json<ApiResponse<StockReservationHistoryResponse>>, ApiError> {
    if matches!(
        (query.reference_type.as_deref(), query.reference_id),
        (Some(_), None) | (None, Some(_))
    ) {
        return Err(ApiError::unprocessable_entity(
            "INVALID_RESERVATION_REFERENCE_FILTER",
            "reference_type and reference_id must be supplied together",
        ));
    }
    if let (Some(from), Some(to)) = (&query.expires_from, &query.expires_to)
        && from > to
    {
        return Err(ApiError::unprocessable_entity(
            "INVALID_RESERVATION_EXPIRY_RANGE",
            "expires_from must be earlier than or equal to expires_to",
        ));
    }

    let reference_type = query
        .reference_type
        .map(ReservationReferenceType::new)
        .transpose()
        .map_err(|error| {
            ApiError::unprocessable_entity("INVALID_RESERVATION_REFERENCE_TYPE", error.to_string())
        })?;
    let status = match query.status.as_deref() {
        Some(value) => Some(StockReservationStatus::parse(value).ok_or_else(|| {
            ApiError::unprocessable_entity(
                "INVALID_RESERVATION_STATUS",
                format!("Unsupported stock reservation status: {value}"),
            )
        })?),
        None => None,
    };

    let filter = StockReservationHistoryFilter {
        inventory_item_id: query.inventory_item_id.map(InventoryItemId::from_uuid),
        warehouse_id: query.warehouse_id.map(WarehouseId::from_uuid),
        reference_type,
        reference_id: query.reference_id,
        status,
        expires_from: query.expires_from,
        expires_to: query.expires_to,
        pagination: Pagination::new(query.page, query.per_page),
    };

    let result = state
        .list_stock_reservations
        .execute(filter)
        .await
        .map_err(map_query_error)?;

    Ok(Json(
        ApiResponse::new(StockReservationHistoryResponse::from(result))
            .with_message("Stock reservations retrieved successfully")
            .with_code("STOCK_RESERVATIONS_RETRIEVED"),
    ))
}

pub(crate) fn map_query_error(
    error: crate::features::inventory::application::StockReservationQueryError,
) -> ApiError {
    use crate::features::inventory::application::ports::StockReservationReadRepositoryError as RepoError;
    match error {
        crate::features::inventory::application::StockReservationQueryError::Repository(
            RepoError::ReservationNotFound,
        ) => ApiError::not_found("STOCK_RESERVATION_NOT_FOUND", "Stock reservation not found"),
        crate::features::inventory::application::StockReservationQueryError::Repository(
            RepoError::InvalidStoredData(message),
        ) => ApiError::internal_server_error().with_internal_detail(message),
        crate::features::inventory::application::StockReservationQueryError::Repository(
            RepoError::Storage(source),
        ) => ApiError::internal_server_error().with_internal_detail(source.to_string()),
    }
}
