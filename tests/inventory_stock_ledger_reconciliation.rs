//! PostgreSQL integration tests for read-only stock ledger reconciliation.

mod common;

use std::sync::Arc;

use byjens_shop::{
    features::inventory::{
        application::{
            ports::{
                StockLedgerReconciliationIssueCode, StockLedgerReconciliationRepository,
            },
            stock_movement_commands::{ReceiveStock, ReceiveStockRequest},
            ReconcileStockLedger,
        },
        domain::{InventoryItemId, WarehouseId},
        infrastructure::{
            PostgresStockLedgerReconciliationRepository, PostgresStockMovementRepository,
        },
    },
    shared::pagination::Pagination,
};
use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

async fn fixture(pool: &byjens_shop::shared::database::DbPool) -> (InventoryItemId, WarehouseId) {
    let item_id = InventoryItemId::new();
    let warehouse_id = WarehouseId::new();
    let mut conn = pool.get().await.expect("test connection");
    let code = format!(
        "R-{}",
        Uuid::new_v4().simple().to_string()[..20].to_ascii_uppercase()
    );
    sql_query(
        "INSERT INTO warehouses (id, code, name, status, created_at, updated_at) VALUES ($1, $2, 'Reconciliation Test Warehouse', 'active', now(), now())",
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

async fn create_receipt(
    pool: &byjens_shop::shared::database::DbPool,
    item: InventoryItemId,
    warehouse: WarehouseId,
) {
    let repository = Arc::new(PostgresStockMovementRepository::new(pool.clone()));
    ReceiveStock::new(repository)
        .execute(ReceiveStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 11,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("receipt");
}

#[tokio::test]
async fn a_consistent_ledger_and_projection_produce_a_clean_report() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    create_receipt(&pool, item, warehouse).await;

    let repository = Arc::new(PostgresStockLedgerReconciliationRepository::new(pool));
    let report = ReconcileStockLedger::new(repository)
        .execute(Pagination::default())
        .await
        .expect("reconciliation report");

    assert!(report.stock_levels_checked >= 1);
    assert!(report.movements_checked >= 1);
    assert_eq!(report.issues.total, 0);
    assert!(report.issues.items.is_empty());
}

#[tokio::test]
async fn reconciliation_reports_projection_sequence_and_quantity_drift() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    create_receipt(&pool, item, warehouse).await;

    let mut conn = pool.get().await.expect("test connection");
    sql_query(
        "ALTER TABLE inventory_stock_levels DISABLE TRIGGER trg_inventory_stock_levels_consistent",
    )
    .execute(&mut conn)
    .await
    .expect("temporarily disable only the deferred consistency trigger");
    sql_query(
        "UPDATE inventory_stock_levels SET on_hand_quantity = 13, last_movement_sequence = 2 WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<sql_types::Uuid, _>(item.value())
    .bind::<sql_types::Uuid, _>(warehouse.value())
    .execute(&mut conn)
    .await
    .expect("inject projection drift");
    sql_query(
        "ALTER TABLE inventory_stock_levels ENABLE TRIGGER trg_inventory_stock_levels_consistent",
    )
    .execute(&mut conn)
    .await
    .expect("restore the consistency trigger");
    drop(conn);

    let repository = Arc::new(PostgresStockLedgerReconciliationRepository::new(pool.clone()));
    let report = ReconcileStockLedger::new(repository)
        .execute(Pagination::new(Some(1), Some(1)))
        .await
        .expect("first reconciliation page");

    assert_eq!(report.issues.total, 2);
    assert_eq!(report.issues.items.len(), 1);
    assert_eq!(
        report.issues.items[0].code,
        StockLedgerReconciliationIssueCode::ProjectionQuantityMismatch
    );

    let repository = PostgresStockLedgerReconciliationRepository::new(pool.clone());
    let second_page = repository
        .reconcile(Pagination::new(Some(2), Some(1)))
        .await
        .expect("second reconciliation page");
    assert_eq!(second_page.issues.total, 2);
    assert_eq!(second_page.issues.items.len(), 1);
    assert_eq!(
        second_page.issues.items[0].code,
        StockLedgerReconciliationIssueCode::ProjectionSequenceMismatch
    );

    let mut conn = pool.get().await.expect("cleanup connection");
    sql_query(
        "UPDATE inventory_stock_levels SET on_hand_quantity = 11, last_movement_sequence = 1 WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<sql_types::Uuid, _>(item.value())
    .bind::<sql_types::Uuid, _>(warehouse.value())
    .execute(&mut conn)
    .await
    .expect("restore the projection invariant");
}
