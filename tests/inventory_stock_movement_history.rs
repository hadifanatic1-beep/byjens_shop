//! PostgreSQL integration tests for the E6 paginated stock movement history.

mod common;

use std::sync::Arc;

use byjens_shop::{
    features::inventory::{
        application::ports::{StockMovementHistoryFilter, StockMovementReadRepository},
        application::stock_movement_commands::{
            AdjustStock, AdjustStockRequest, IssueStock, IssueStockRequest, ReceiveStock,
            ReceiveStockRequest,
        },
        domain::{
            InventoryItemId, MovementReasonCode, MovementSource, MovementSourceType,
            StockMovementId, StockMovementType, WarehouseId,
        },
        infrastructure::PostgresStockMovementReadRepository,
    },
    shared::pagination::Pagination,
};
use chrono::{Duration, Utc};
use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

async fn fixture(pool: &byjens_shop::shared::database::DbPool) -> (InventoryItemId, WarehouseId) {
    let item_id = InventoryItemId::new();
    let warehouse_id = WarehouseId::new();
    let mut conn = pool.get().await.expect("test connection");
    let code = format!(
        "H-{}",
        Uuid::new_v4().simple().to_string()[..20].to_ascii_uppercase()
    );
    sql_query(
        "INSERT INTO warehouses (id, code, name, status, created_at, updated_at) VALUES ($1, $2, 'History Test Warehouse', 'active', now(), now())",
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

fn history_filter(item: InventoryItemId, warehouse: WarehouseId) -> StockMovementHistoryFilter {
    StockMovementHistoryFilter {
        inventory_item_id: item,
        warehouse_id: warehouse,
        movement_type: None,
        recorded_from: None,
        recorded_to: None,
        source_type: None,
        source_id: None,
        pagination: Pagination::default(),
    }
}

#[tokio::test]
async fn history_is_ordered_by_sequence_and_paginates_without_loading_the_full_ledger() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let write_repository = Arc::new(
        byjens_shop::features::inventory::infrastructure::PostgresStockMovementRepository::new(
            pool.clone(),
        ),
    );

    ReceiveStock::new(write_repository.clone())
        .execute(ReceiveStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 20,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("first receipt");
    IssueStock::new(write_repository.clone())
        .execute(IssueStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 3,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("issue");
    AdjustStock::new(write_repository)
        .execute(AdjustStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity_delta: 2,
            reason_code: MovementReasonCode::new("cycle_count").unwrap(),
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("adjustment");

    let reader = PostgresStockMovementReadRepository::new(pool);
    let first_page = reader
        .list_history(StockMovementHistoryFilter {
            pagination: Pagination::new(Some(1), Some(2)),
            ..history_filter(item, warehouse)
        })
        .await
        .expect("first page");
    assert_eq!(first_page.total, 3);
    assert_eq!(first_page.items.len(), 2);
    assert_eq!(
        first_page
            .items
            .iter()
            .map(|entry| entry.sequence())
            .collect::<Vec<_>>(),
        vec![1, 2]
    );

    let second_page = reader
        .list_history(StockMovementHistoryFilter {
            pagination: Pagination::new(Some(2), Some(2)),
            ..history_filter(item, warehouse)
        })
        .await
        .expect("second page");
    assert_eq!(second_page.total, 3);
    assert_eq!(second_page.items.len(), 1);
    assert_eq!(second_page.items[0].sequence(), 3);
}

#[tokio::test]
async fn history_filters_by_type_date_range_and_source_correlation() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let write_repository = Arc::new(
        byjens_shop::features::inventory::infrastructure::PostgresStockMovementRepository::new(
            pool.clone(),
        ),
    );
    let source_id = Uuid::new_v4();
    let source = MovementSource::new(
        MovementSourceType::new("supplier_delivery").unwrap(),
        source_id,
    );
    ReceiveStock::new(write_repository.clone())
        .execute(ReceiveStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 10,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: Some(source),
        })
        .await
        .expect("source-correlated receipt");
    IssueStock::new(write_repository)
        .execute(IssueStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 1,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("unrelated issue");

    let now = Utc::now();
    let reader = PostgresStockMovementReadRepository::new(pool);
    let filtered = reader
        .list_history(StockMovementHistoryFilter {
            movement_type: Some(StockMovementType::Receipt),
            recorded_from: Some(now - Duration::minutes(5)),
            recorded_to: Some(now + Duration::minutes(5)),
            source_type: Some(MovementSourceType::new("supplier_delivery").unwrap()),
            source_id: Some(source_id),
            ..history_filter(item, warehouse)
        })
        .await
        .expect("filtered history");
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items.len(), 1);
    assert_eq!(filtered.items[0].sequence(), 1);
    assert_eq!(filtered.items[0].source().unwrap().source_id(), source_id);
}

#[tokio::test]
async fn history_rejects_unknown_item_or_warehouse_instead_of_returning_empty_success() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let reader = PostgresStockMovementReadRepository::new(pool);

    let missing_item = reader
        .list_history(history_filter(InventoryItemId::new(), warehouse))
        .await;
    assert!(matches!(
        missing_item,
        Err(
            byjens_shop::features::inventory::application::ports::StockMovementReadRepositoryError::InventoryItemNotFound
        )
    ));

    let missing_warehouse = reader
        .list_history(history_filter(item, WarehouseId::new()))
        .await;
    assert!(matches!(
        missing_warehouse,
        Err(
            byjens_shop::features::inventory::application::ports::StockMovementReadRepositoryError::WarehouseNotFound
        )
    ));
}

#[tokio::test]
async fn movement_detail_returns_the_scoped_immutable_ledger_entry() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    let write_repository = Arc::new(
        byjens_shop::features::inventory::infrastructure::PostgresStockMovementRepository::new(
            pool.clone(),
        ),
    );
    let created = ReceiveStock::new(write_repository)
        .execute(ReceiveStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 7,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("receipt");

    let reader = PostgresStockMovementReadRepository::new(pool);
    let found = reader
        .find_by_id(item, warehouse, created.movement.id())
        .await
        .expect("movement detail");
    assert_eq!(found.id(), created.movement.id());
    assert_eq!(
        found.inventory_item_id(),
        created.movement.inventory_item_id()
    );
    assert_eq!(found.warehouse_id(), created.movement.warehouse_id());
    assert_eq!(found.sequence(), created.movement.sequence());
    assert_eq!(found.movement_type(), created.movement.movement_type());
    assert_eq!(found.quantity_delta(), created.movement.quantity_delta());
    assert_eq!(found.quantity_before(), created.movement.quantity_before());
    assert_eq!(found.quantity_after(), created.movement.quantity_after());
    assert_eq!(found.reason_code(), created.movement.reason_code());
    assert_eq!(found.idempotency_key(), created.movement.idempotency_key());
    assert_eq!(found.source(), created.movement.source());
    // PostgreSQL TIMESTAMPTZ stores microsecond precision.
    assert_eq!(
        found.recorded_at().timestamp_micros(),
        created.movement.recorded_at().timestamp_micros()
    );

    let missing = reader
        .find_by_id(item, warehouse, StockMovementId::new())
        .await;
    assert!(matches!(
        missing,
        Err(
            byjens_shop::features::inventory::application::ports::StockMovementReadRepositoryError::StockMovementNotFound
        )
    ));

    let wrong_scope = reader
        .find_by_id(InventoryItemId::new(), warehouse, created.movement.id())
        .await;
    assert!(matches!(
        wrong_scope,
        Err(
            byjens_shop::features::inventory::application::ports::StockMovementReadRepositoryError::StockMovementNotFound
        )
    ));
}
