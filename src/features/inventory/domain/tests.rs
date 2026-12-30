use chrono::{TimeZone, Utc};
use uuid::Uuid;

use crate::integrations::sellable_item::SellableItemReference;

use super::{
    value_objects::InventoryItemId, InventoryDomainError, InventoryItem, StockLevel, Warehouse,
    WarehouseCode, WarehouseId, WarehouseName, WarehouseStatus,
};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 31, 12, 0, 0).unwrap()
}

#[test]
fn warehouse_code_is_trimmed_and_normalized_to_uppercase() {
    let code = WarehouseCode::new("  north-01 ").unwrap();
    assert_eq!(code.as_str(), "NORTH-01");
}

#[test]
fn warehouse_code_rejects_invalid_segments() {
    for value in [
        "",
        "-NORTH",
        "NORTH-",
        "NORTH--01",
        "NORTH 01",
        "ن-01",
    ] {
        assert!(WarehouseCode::new(value).is_err(), "accepted {value:?}");
    }
}

#[test]
fn warehouse_name_is_trimmed_and_cannot_be_blank() {
    assert_eq!(
        WarehouseName::new("  Main warehouse ").unwrap().as_str(),
        "Main warehouse"
    );
    assert!(WarehouseName::new("   ").is_err());
}

#[test]
fn warehouse_reconstitution_rejects_invalid_timestamps() {
    let time = now();
    assert_eq!(
        Warehouse::reconstitute(
            WarehouseId::new(),
            "MAIN",
            "Main",
            WarehouseStatus::Active,
            time,
            time - chrono::Duration::seconds(1),
        ),
        Err(InventoryDomainError::InvalidStoredTimestamps)
    );
}

#[test]
fn inventory_item_references_sellable_identity_through_integration_contract() {
    let external_id = Uuid::new_v4();
    let reference = SellableItemReference::from_uuid(external_id);
    let item = InventoryItem::create(InventoryItemId::new(), reference, now());
    assert_eq!(item.sellable_item().value(), external_id);
}

#[test]
fn stock_level_defaults_to_zero_and_available_is_derived() {
    let level = StockLevel::empty(InventoryItemId::new(), WarehouseId::new(), now());
    assert_eq!(level.on_hand_quantity(), 0);
    assert_eq!(level.reserved_quantity(), 0);
    assert_eq!(level.available_quantity(), 0);
}

#[test]
fn stock_level_rejects_negative_and_over_reserved_quantities() {
    let item_id = InventoryItemId::new();
    let warehouse_id = WarehouseId::new();
    assert_eq!(
        StockLevel::reconstitute(item_id, warehouse_id, -1, 0, now()),
        Err(InventoryDomainError::NegativeOnHandQuantity)
    );
    assert_eq!(
        StockLevel::reconstitute(item_id, warehouse_id, 1, -1, now()),
        Err(InventoryDomainError::NegativeReservedQuantity)
    );
    assert_eq!(
        StockLevel::reconstitute(item_id, warehouse_id, 1, 2, now()),
        Err(InventoryDomainError::ReservedExceedsOnHand)
    );
}
