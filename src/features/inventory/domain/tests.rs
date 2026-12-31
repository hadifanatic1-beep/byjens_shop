use chrono::{TimeZone, Utc};
use uuid::Uuid;

use crate::integrations::sellable_item::SellableItemReference;

use super::{
    InventoryDomainError, InventoryItem, MovementReasonCode, StockLevel, StockMovement,
    StockMovementType, Warehouse, WarehouseCode, WarehouseId, WarehouseName, WarehouseStatus,
    value_objects::{InventoryItemId, StockMovementId},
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
    for value in ["", "-NORTH", "NORTH-", "NORTH--01", "NORTH 01", "ن-01"] {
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
        StockLevel::reconstitute(item_id, warehouse_id, -1, 0, 0, now()),
        Err(InventoryDomainError::NegativeOnHandQuantity)
    );
    assert_eq!(
        StockLevel::reconstitute(item_id, warehouse_id, 1, -1, 0, now()),
        Err(InventoryDomainError::NegativeReservedQuantity)
    );
    assert_eq!(
        StockLevel::reconstitute(item_id, warehouse_id, 1, 2, 0, now()),
        Err(InventoryDomainError::ReservedExceedsOnHand)
    );
}

#[test]
fn stock_level_starts_with_zero_movement_sequence() {
    let level = StockLevel::empty(InventoryItemId::new(), WarehouseId::new(), now());
    assert_eq!(level.last_movement_sequence(), 0);
}

#[test]
fn stock_level_rejects_negative_movement_sequence() {
    assert_eq!(
        StockLevel::reconstitute(
            InventoryItemId::new(),
            WarehouseId::new(),
            0,
            0,
            -1,
            now(),
        ),
        Err(InventoryDomainError::NegativeLastMovementSequence)
    );
}

#[test]
fn receipt_movement_derives_positive_balance() {
    let movement = StockMovement::record(
        StockMovementId::new(),
        InventoryItemId::new(),
        WarehouseId::new(),
        1,
        StockMovementType::Receipt,
        12,
        0,
        None,
        Uuid::new_v4(),
        None,
        now(),
    )
    .unwrap();

    assert_eq!(movement.quantity_before(), 0);
    assert_eq!(movement.quantity_after(), 12);
    assert_eq!(movement.quantity_delta(), 12);
}

#[test]
fn issue_movement_requires_negative_delta_and_non_negative_result() {
    let movement = StockMovement::record(
        StockMovementId::new(),
        InventoryItemId::new(),
        WarehouseId::new(),
        2,
        StockMovementType::Issue,
        -3,
        8,
        None,
        Uuid::new_v4(),
        None,
        now(),
    )
    .unwrap();
    assert_eq!(movement.quantity_after(), 5);

    assert_eq!(
        StockMovement::record(
            StockMovementId::new(),
            InventoryItemId::new(),
            WarehouseId::new(),
            2,
            StockMovementType::Issue,
            -9,
            8,
            None,
            Uuid::new_v4(),
            None,
            now(),
        ),
        Err(InventoryDomainError::NegativeMovementBalance)
    );
}

#[test]
fn movement_type_sign_and_non_zero_delta_are_enforced() {
    let args = (
        InventoryItemId::new(),
        WarehouseId::new(),
        Uuid::new_v4(),
    );
    assert_eq!(
        StockMovement::record(
            StockMovementId::new(),
            args.0,
            args.1,
            1,
            StockMovementType::Receipt,
            -1,
            0,
            None,
            args.2,
            None,
            now(),
        ),
        Err(InventoryDomainError::InvalidMovementSign)
    );
    assert_eq!(
        StockMovement::record(
            StockMovementId::new(),
            args.0,
            args.1,
            1,
            StockMovementType::Receipt,
            0,
            0,
            None,
            args.2,
            None,
            now(),
        ),
        Err(InventoryDomainError::ZeroMovementQuantity)
    );
}

#[test]
fn adjustment_requires_reason_code() {
    assert_eq!(
        StockMovement::record(
            StockMovementId::new(),
            InventoryItemId::new(),
            WarehouseId::new(),
            1,
            StockMovementType::Adjustment,
            2,
            4,
            None,
            Uuid::new_v4(),
            None,
            now(),
        ),
        Err(InventoryDomainError::MovementReasonRequired)
    );

    let reason = MovementReasonCode::new("cycle_count").unwrap();
    let movement = StockMovement::record(
        StockMovementId::new(),
        InventoryItemId::new(),
        WarehouseId::new(),
        1,
        StockMovementType::Adjustment,
        -1,
        4,
        Some(reason),
        Uuid::new_v4(),
        None,
        now(),
    )
    .unwrap();
    assert_eq!(movement.quantity_after(), 3);
}

#[test]
fn opening_balance_is_a_positive_sequence_one_from_zero() {
    let reason = MovementReasonCode::new("opening_balance").unwrap();
    let movement = StockMovement::record(
        StockMovementId::new(),
        InventoryItemId::new(),
        WarehouseId::new(),
        1,
        StockMovementType::OpeningBalance,
        20,
        0,
        Some(reason),
        Uuid::new_v4(),
        None,
        now(),
    )
    .unwrap();
    assert_eq!(movement.quantity_after(), 20);
}

#[test]
fn movement_reconstitution_checks_persisted_arithmetic() {
    assert_eq!(
        StockMovement::reconstitute(
            StockMovementId::new(),
            InventoryItemId::new(),
            WarehouseId::new(),
            1,
            StockMovementType::Receipt,
            4,
            0,
            5,
            None,
            Uuid::new_v4(),
            None,
            now(),
        ),
        Err(InventoryDomainError::InconsistentMovementQuantities)
    );
}

#[test]
fn movement_reason_codes_must_be_lowercase_snake_case() {
    assert!(MovementReasonCode::new("cycle_count").is_ok());
    for invalid in ["", "CycleCount", "cycle-count", "_leading", "trailing_", "two__words"] {
        assert!(MovementReasonCode::new(invalid).is_err(), "accepted {invalid:?}");
    }
}

#[test]
fn stock_level_rejects_non_zero_balance_without_movement_history() {
    assert_eq!(
        StockLevel::reconstitute(
            InventoryItemId::new(),
            WarehouseId::new(),
            3,
            0,
            0,
            now(),
        ),
        Err(InventoryDomainError::StockLevelWithoutMovementHistory)
    );
}

#[test]
fn movement_quantity_overflow_is_rejected() {
    assert_eq!(
        StockMovement::record(
            StockMovementId::new(),
            InventoryItemId::new(),
            WarehouseId::new(),
            1,
            StockMovementType::Receipt,
            1,
            i64::MAX,
            None,
            Uuid::new_v4(),
            None,
            now(),
        ),
        Err(InventoryDomainError::MovementQuantityOverflow)
    );
}
