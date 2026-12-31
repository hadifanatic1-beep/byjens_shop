use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::inventory::{
        application::ports::StockMovementHistoryFilter,
        domain::{InventoryItemId, MovementSourceType, StockMovementType, WarehouseId},
        presentation::http::{
            requests::ListStockMovementsQuery, responses::StockMovementHistoryResponse,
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

pub async fn list_stock_movement_history(
    State(state): State<InventoryReaderState>,
    ApiPath((inventory_item_id, warehouse_id)): ApiPath<(Uuid, Uuid)>,
    ValidatedQuery(query): ValidatedQuery<ListStockMovementsQuery>,
) -> Result<Json<ApiResponse<StockMovementHistoryResponse>>, ApiError> {
    let movement_type = query
        .movement_type
        .as_deref()
        .map(|value| {
            StockMovementType::parse(value).ok_or_else(|| {
                ApiError::unprocessable_entity(
                    "INVALID_MOVEMENT_TYPE",
                    format!("Unsupported stock movement type: {value}"),
                )
            })
        })
        .transpose()?;

    if matches!(
        (query.source_type.as_deref(), query.source_id),
        (Some(_), None) | (None, Some(_))
    ) {
        return Err(ApiError::unprocessable_entity(
            "INVALID_MOVEMENT_SOURCE_FILTER",
            "source_type and source_id must be supplied together",
        ));
    }

    if let (Some(from), Some(to)) = (query.recorded_from, query.recorded_to)
        && from > to
    {
        return Err(ApiError::unprocessable_entity(
            "INVALID_MOVEMENT_DATE_RANGE",
            "recorded_from must be earlier than or equal to recorded_to",
        ));
    }

    let source_type = query
        .source_type
        .map(MovementSourceType::new)
        .transpose()
        .map_err(|error| {
            ApiError::unprocessable_entity("INVALID_MOVEMENT_SOURCE_TYPE", error.to_string())
        })?;

    let filter = StockMovementHistoryFilter {
        inventory_item_id: InventoryItemId::from_uuid(inventory_item_id),
        warehouse_id: WarehouseId::from_uuid(warehouse_id),
        movement_type,
        recorded_from: query.recorded_from,
        recorded_to: query.recorded_to,
        source_type,
        source_id: query.source_id,
        pagination: Pagination::new(query.page, query.per_page),
    };

    let result = state
        .list_stock_movement_history
        .execute(filter)
        .await
        .map_err(map_history_error)?;

    let response = ApiResponse::new(StockMovementHistoryResponse::from(result))
        .with_message("Stock movement history retrieved successfully")
        .with_code("STOCK_MOVEMENT_HISTORY_RETRIEVED");

    Ok(Json(response))
}

fn map_history_error(
    error: crate::features::inventory::application::ListStockMovementHistoryError,
) -> ApiError {
    use crate::features::inventory::application::ports::StockMovementReadRepositoryError as RepoError;

    match error {
        crate::features::inventory::application::ListStockMovementHistoryError::Repository(
            RepoError::InventoryItemNotFound,
        ) => ApiError::not_found("INVENTORY_ITEM_NOT_FOUND", "Inventory item not found"),
        crate::features::inventory::application::ListStockMovementHistoryError::Repository(
            RepoError::WarehouseNotFound,
        ) => ApiError::not_found("WAREHOUSE_NOT_FOUND", "Warehouse not found"),
        crate::features::inventory::application::ListStockMovementHistoryError::Repository(
            RepoError::StockMovementNotFound,
        ) => ApiError::not_found("STOCK_MOVEMENT_NOT_FOUND", "Stock movement not found"),
        crate::features::inventory::application::ListStockMovementHistoryError::Repository(
            RepoError::InvalidStoredData(message),
        ) => ApiError::internal_server_error().with_internal_detail(message),
        crate::features::inventory::application::ListStockMovementHistoryError::Repository(
            RepoError::Storage(source),
        ) => ApiError::internal_server_error().with_internal_detail(source.to_string()),
    }
}
