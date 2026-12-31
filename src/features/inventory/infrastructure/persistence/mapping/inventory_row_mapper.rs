use crate::{
    features::inventory::{
        application::ports::InventoryRepositoryError,
        domain::{
            InventoryItem, InventoryItemId, InventoryItemStatus, StockLevel, Warehouse,
            WarehouseId, WarehouseStatus,
        },
        infrastructure::persistence::models::{InventoryItemRow, StockLevelRow, WarehouseRow},
    },
    integrations::sellable_item::SellableItemReference,
};

pub(in crate::features::inventory::infrastructure::persistence) fn map_warehouse_row(
    row: WarehouseRow,
) -> Result<Warehouse, InventoryRepositoryError> {
    let status = WarehouseStatus::parse(&row.status).ok_or_else(|| {
        InventoryRepositoryError::InvalidStoredData("Unknown warehouse status".to_owned())
    })?;

    Warehouse::reconstitute(
        WarehouseId::from_uuid(row.id),
        row.code,
        row.name,
        status,
        row.created_at,
        row.updated_at,
    )
    .map_err(|error| InventoryRepositoryError::InvalidStoredData(error.to_string()))
}

pub(in crate::features::inventory::infrastructure::persistence) fn map_inventory_item_row(
    row: InventoryItemRow,
) -> Result<InventoryItem, InventoryRepositoryError> {
    InventoryItem::reconstitute_with_lifecycle(
        InventoryItemId::from_uuid(row.id),
        SellableItemReference::from_uuid(row.sellable_item_id),
        row.created_at,
        InventoryItemStatus::parse(&row.status).ok_or_else(|| {
            InventoryRepositoryError::InvalidStoredData("Unknown inventory item status".to_owned())
        })?,
        u8::try_from(row.lifecycle_revision).map_err(|_| {
            InventoryRepositoryError::InvalidStoredData(
                "Invalid inventory lifecycle revision".to_owned(),
            )
        })?,
    )
    .ok_or_else(|| {
        InventoryRepositoryError::InvalidStoredData(
            "Inconsistent inventory item lifecycle".to_owned(),
        )
    })
}

pub(in crate::features::inventory::infrastructure::persistence) fn map_stock_level_row(
    row: StockLevelRow,
) -> Result<StockLevel, InventoryRepositoryError> {
    StockLevel::reconstitute(
        InventoryItemId::from_uuid(row.inventory_item_id),
        WarehouseId::from_uuid(row.warehouse_id),
        row.on_hand_quantity,
        row.reserved_quantity,
        row.last_movement_sequence,
        row.updated_at,
    )
    .map_err(|error| InventoryRepositoryError::InvalidStoredData(error.to_string()))
}
