use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::inventory::{
        domain::{InventoryItemId, StockMovementId, WarehouseId},
        presentation::http::responses::StockMovementHistoryItemResponse,
        state::InventoryReaderState,
    },
    shared::{
        http::{
            error::ApiError,
            extractors::ApiPath,
            response::ApiResponse,
        },
    },
};

pub async fn get_stock_movement(
    State(state): State<InventoryReaderState>,
    ApiPath((inventory_item_id, warehouse_id, movement_id)): ApiPath<(Uuid, Uuid, Uuid)>,
) -> Result<Json<ApiResponse<StockMovementHistoryItemResponse>>, ApiError> {
    let movement = state
        .get_stock_movement
        .execute(
            InventoryItemId::from_uuid(inventory_item_id),
            WarehouseId::from_uuid(warehouse_id),
            StockMovementId::from_uuid(movement_id),
        )
        .await
        .map_err(map_get_error)?;

    let response = ApiResponse::new(StockMovementHistoryItemResponse::from(movement))
        .with_message("Stock movement retrieved successfully")
        .with_code("STOCK_MOVEMENT_RETRIEVED");

    Ok(Json(response))
}

fn map_get_error(
    error: crate::features::inventory::application::GetStockMovementError,
) -> ApiError {
    use crate::features::inventory::application::ports::StockMovementReadRepositoryError as RepoError;

    match error {
        crate::features::inventory::application::GetStockMovementError::Repository(
            RepoError::StockMovementNotFound,
        ) => ApiError::not_found("STOCK_MOVEMENT_NOT_FOUND", "Stock movement not found"),
        crate::features::inventory::application::GetStockMovementError::Repository(
            RepoError::InvalidStoredData(message),
        ) => ApiError::internal_server_error().with_internal_detail(message),
        crate::features::inventory::application::GetStockMovementError::Repository(
            RepoError::Storage(source),
        ) => ApiError::internal_server_error().with_internal_detail(source.to_string()),
        crate::features::inventory::application::GetStockMovementError::Repository(
            RepoError::InventoryItemNotFound | RepoError::WarehouseNotFound,
        ) => ApiError::not_found("STOCK_MOVEMENT_NOT_FOUND", "Stock movement not found"),
    }
}
