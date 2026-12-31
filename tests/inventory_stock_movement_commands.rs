//! PostgreSQL integration tests for atomic Inventory stock movement commands.

mod common;

use std::sync::Arc;

use byjens_shop::features::inventory::{
    application::{
        ports::{StockMovementRepository, StockMovementRepositoryError},
        stock_movement_commands::{
            AdjustStock, AdjustStockRequest, IssueStock, IssueStockRequest, ReceiveStock,
            ReceiveStockRequest,
        },
    },
    domain::{InventoryItemId, MovementReasonCode, WarehouseId},
    infrastructure::persistence::PostgresStockMovementRepository,
};
use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

async fn fixture(pool: &byjens_shop::shared::database::DbPool) -> (InventoryItemId, WarehouseId) {
    let item_id = InventoryItemId::new();
    let warehouse_id = WarehouseId::new();
    let mut conn = pool.get().await.expect("test connection");
    let code = format!(
        "T-{}",
        Uuid::new_v4().simple().to_string()[..20].to_ascii_uppercase()
    );
    sql_query(
        "INSERT INTO warehouses (id, code, name, status, created_at, updated_at) VALUES ($1, $2, 'Movement Test Warehouse', 'active', now(), now())",
    )
    .bind::<sql_types::Uuid, _>(warehouse_id.value())
    .bind::<sql_types::Text, _>(code)
    .execute(&mut conn)
    .await
    .expect("warehouse fixture");
    sql_query(
        "INSERT INTO inventory_items (id, sellable_item_id, created_at, status, lifecycle_revision) VALUES ($1, $2, now(), 'active', 1)",
    )
    .bind::<sql_types::Uuid, _>(item_id.value())
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(&mut conn)
    .await
    .expect("inventory item fixture");
    (item_id, warehouse_id)
}

fn repo(pool: &byjens_shop::shared::database::DbPool) -> Arc<dyn StockMovementRepository> {
    Arc::new(PostgresStockMovementRepository::new(pool.clone()))
}

#[tokio::test]
async fn receive_issue_and_adjust_are_atomic_and_sequence_in_order() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let repository = repo(&pool);

    let received = ReceiveStock::new(repository.clone())
        .execute(ReceiveStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 20,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("receipt succeeds");
    assert_eq!(received.movement.quantity_delta(), 20);
    assert_eq!(received.stock_level.on_hand_quantity(), 20);
    assert_eq!(received.movement.sequence(), 1);

    let issued = IssueStock::new(repository.clone())
        .execute(IssueStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 5,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("issue succeeds");
    assert_eq!(issued.movement.quantity_delta(), -5);
    assert_eq!(issued.stock_level.on_hand_quantity(), 15);
    assert_eq!(issued.movement.sequence(), 2);

    let adjusted = AdjustStock::new(repository)
        .execute(AdjustStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity_delta: -3,
            reason_code: MovementReasonCode::new("cycle_count").unwrap(),
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("adjustment succeeds");
    assert_eq!(adjusted.stock_level.on_hand_quantity(), 12);
    assert_eq!(adjusted.movement.sequence(), 3);
}

#[tokio::test]
async fn idempotency_replays_same_command_and_rejects_changed_payload() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let repository = repo(&pool);
    let key = Uuid::new_v4();
    let request = ReceiveStockRequest {
        inventory_item_id: item,
        warehouse_id: warehouse,
        quantity: 9,
        reason_code: None,
        idempotency_key: key,
        source: None,
    };

    let first = ReceiveStock::new(repository.clone())
        .execute(request.clone())
        .await
        .expect("first receipt");
    let replay = ReceiveStock::new(repository.clone())
        .execute(request)
        .await
        .expect("idempotent replay");
    assert!(!first.replayed);
    assert!(replay.replayed);
    assert_eq!(first.movement.id(), replay.movement.id());
    assert_eq!(replay.stock_level.on_hand_quantity(), 9);

    let conflict = ReceiveStock::new(repository)
        .execute(ReceiveStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 10,
            reason_code: None,
            idempotency_key: key,
            source: None,
        })
        .await;
    assert!(matches!(
        conflict,
        Err(
            byjens_shop::features::inventory::application::stock_movement_commands::StockMovementCommandError::Repository(
                StockMovementRepositoryError::IdempotencyConflict
            )
        )
    ));
}

#[tokio::test]
async fn issue_cannot_reduce_on_hand_below_reserved_quantity() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let repository = repo(&pool);
    ReceiveStock::new(repository.clone())
        .execute(ReceiveStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 10,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("initial receipt");

    let mut conn = pool.get().await.expect("test connection");
    sql_query(
        "UPDATE inventory_stock_levels SET reserved_quantity = 4 WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<sql_types::Uuid, _>(item.value())
    .bind::<sql_types::Uuid, _>(warehouse.value())
    .execute(&mut conn)
    .await
    .expect("reserve fixture quantity");

    let result = IssueStock::new(repository)
        .execute(IssueStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 7,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await;
    assert!(matches!(
        result,
        Err(
            byjens_shop::features::inventory::application::stock_movement_commands::StockMovementCommandError::Repository(
                StockMovementRepositoryError::InsufficientAvailableStock
            )
        )
    ));
}

#[tokio::test]
async fn concurrent_receipts_get_consecutive_sequences_and_correct_balance() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let repository = repo(&pool);
    let first_command = ReceiveStock::new(repository.clone());
    let second_command = ReceiveStock::new(repository);
    let first = first_command.execute(ReceiveStockRequest {
        inventory_item_id: item,
        warehouse_id: warehouse,
        quantity: 4,
        reason_code: None,
        idempotency_key: Uuid::new_v4(),
        source: None,
    });
    let second = second_command.execute(ReceiveStockRequest {
        inventory_item_id: item,
        warehouse_id: warehouse,
        quantity: 6,
        reason_code: None,
        idempotency_key: Uuid::new_v4(),
        source: None,
    });
    let (first, second) = tokio::join!(first, second);
    let mut sequences = [
        first.expect("first receipt").movement.sequence(),
        second.expect("second receipt").movement.sequence(),
    ];
    sequences.sort_unstable();
    assert_eq!(sequences, [1, 2]);

    let mut conn = pool.get().await.expect("test connection");
    #[derive(diesel::QueryableByName)]
    struct BalanceRow {
        #[diesel(sql_type = sql_types::BigInt)]
        on_hand_quantity: i64,
    }
    let balance = sql_query(
        "SELECT on_hand_quantity FROM inventory_stock_levels WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<sql_types::Uuid, _>(item.value())
    .bind::<sql_types::Uuid, _>(warehouse.value())
    .get_result::<BalanceRow>(&mut conn)
    .await
    .expect("stock balance");
    assert_eq!(balance.on_hand_quantity, 10);
}

#[tokio::test]
async fn retired_items_and_inactive_warehouses_reject_new_movements() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let repository = repo(&pool);

    let (retired_item, active_warehouse) = fixture(&pool).await;
    let mut conn = pool.get().await.expect("test connection");
    sql_query(
        "UPDATE inventory_items SET status = 'retired', lifecycle_revision = 2 WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(retired_item.value())
        .execute(&mut conn)
        .await
        .expect("retire inventory item");

    let retired_result = ReceiveStock::new(repository.clone())
        .execute(ReceiveStockRequest {
            inventory_item_id: retired_item,
            warehouse_id: active_warehouse,
            quantity: 3,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await;
    assert!(matches!(
        retired_result,
        Err(
            byjens_shop::features::inventory::application::stock_movement_commands::StockMovementCommandError::Repository(
                StockMovementRepositoryError::InventoryItemRetired
            )
        )
    ));

    let (active_item, inactive_warehouse) = fixture(&pool).await;
    sql_query("UPDATE warehouses SET status = 'inactive', updated_at = now() WHERE id = $1")
        .bind::<sql_types::Uuid, _>(inactive_warehouse.value())
        .execute(&mut conn)
        .await
        .expect("deactivate warehouse");

    let inactive_result = ReceiveStock::new(repository)
        .execute(ReceiveStockRequest {
            inventory_item_id: active_item,
            warehouse_id: inactive_warehouse,
            quantity: 3,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await;
    assert!(matches!(
        inactive_result,
        Err(
            byjens_shop::features::inventory::application::stock_movement_commands::StockMovementCommandError::Repository(
                StockMovementRepositoryError::WarehouseInactive
            )
        )
    ));
}

#[tokio::test]
async fn concurrent_same_key_requests_apply_one_movement_and_replay_the_winner() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let repository = repo(&pool);
    let request = ReceiveStockRequest {
        inventory_item_id: item,
        warehouse_id: warehouse,
        quantity: 8,
        reason_code: None,
        idempotency_key: Uuid::new_v4(),
        source: None,
    };
    let first_command = ReceiveStock::new(repository.clone());
    let second_command = ReceiveStock::new(repository);
    let first = first_command.execute(request.clone());
    let second = second_command.execute(request);
    let (first, second) = tokio::join!(first, second);
    let first = first.expect("first duplicate request succeeds");
    let second = second.expect("second duplicate request succeeds");

    assert_eq!(first.movement.id(), second.movement.id());
    assert_ne!(first.replayed, second.replayed);
    assert_eq!(first.stock_level.on_hand_quantity(), 8);
    assert_eq!(second.stock_level.on_hand_quantity(), 8);
    assert_eq!(first.movement.sequence(), 1);
    assert_eq!(second.movement.sequence(), 1);
}
