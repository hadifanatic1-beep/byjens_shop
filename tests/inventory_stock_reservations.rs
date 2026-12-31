//! PostgreSQL integration tests for atomic stock reservations and fulfillment.

mod common;

use std::sync::Arc;

use byjens_shop::features::inventory::infrastructure::{
    PostgresStockMovementRepository, PostgresStockReservationReadRepository,
};
use byjens_shop::features::inventory::{
    application::{
        ExpireDueStockReservations, ExpireDueStockReservationsRequest,
        ports::{
            StockMovementRepository, StockMovementRepositoryError, StockReservationHistoryFilter,
            StockReservationReadRepository, StockReservationRepository,
            StockReservationRepositoryError,
        },
        stock_movement_commands::{
            IssueStock, IssueStockRequest, ReceiveStock, ReceiveStockRequest,
        },
        stock_reservation_commands::{
            FulfillStockReservation, FulfillStockReservationRequest, ReleaseStock,
            ReleaseStockRequest, ReserveStock, ReserveStockRequest,
        },
    },
    domain::{InventoryItemId, ReservationReferenceType, StockReservationStatus, WarehouseId},
    infrastructure::PostgresStockReservationRepository,
};
use byjens_shop::shared::pagination::Pagination;
use chrono::{Duration, Utc};
use diesel::{prelude::*, sql_query, sql_types};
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
        "INSERT INTO warehouses (id, code, name, status, created_at, updated_at) VALUES ($1, $2, 'Reservation Test Warehouse', 'active', now(), now())",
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

fn reservation_repo(
    pool: &byjens_shop::shared::database::DbPool,
) -> Arc<dyn StockReservationRepository> {
    Arc::new(PostgresStockReservationRepository::new(pool.clone()))
}

fn movement_repo(pool: &byjens_shop::shared::database::DbPool) -> Arc<dyn StockMovementRepository> {
    Arc::new(PostgresStockMovementRepository::new(pool.clone()))
}

async fn receive(
    pool: &byjens_shop::shared::database::DbPool,
    item: InventoryItemId,
    warehouse: WarehouseId,
    quantity: i64,
) {
    ReceiveStock::new(movement_repo(pool))
        .execute(ReceiveStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await
        .expect("opening receipt");
}

fn reserve_request(
    item: InventoryItemId,
    warehouse: WarehouseId,
    quantity: i64,
    key: Uuid,
) -> ReserveStockRequest {
    ReserveStockRequest {
        inventory_item_id: item,
        warehouse_id: warehouse,
        reference_type: ReservationReferenceType::new("sales_order").unwrap(),
        reference_id: Uuid::new_v4(),
        quantity,
        idempotency_key: key,
        expires_at: None,
    }
}

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = sql_types::BigInt)]
    count: i64,
}

async fn count(
    pool: &byjens_shop::shared::database::DbPool,
    table: &str,
    where_clause: &str,
    id: Uuid,
) -> i64 {
    let query = format!("SELECT COUNT(*) AS count FROM {table} WHERE {where_clause}");
    let mut conn = pool.get().await.expect("test connection");
    sql_query(query)
        .bind::<sql_types::Uuid, _>(id)
        .get_result::<CountRow>(&mut conn)
        .await
        .expect("count query")
        .count
}

#[tokio::test]
async fn reserve_release_and_fulfill_update_projection_and_ledger_atomically() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    receive(&pool, item, warehouse, 10).await;

    let reservation = ReserveStock::new(reservation_repo(&pool))
        .execute(reserve_request(item, warehouse, 7, Uuid::new_v4()))
        .await
        .expect("reservation succeeds");
    assert_eq!(reservation.stock_level.on_hand_quantity(), 10);
    assert_eq!(reservation.stock_level.reserved_quantity(), 7);
    assert_eq!(reservation.stock_level.available_quantity(), 3);
    assert!(reservation.movement.is_none());

    let blocked_issue = IssueStock::new(movement_repo(&pool))
        .execute(IssueStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 4,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
        .await;
    assert!(matches!(
        blocked_issue,
        Err(
            byjens_shop::features::inventory::application::stock_movement_commands::StockMovementCommandError::Repository(
                StockMovementRepositoryError::InsufficientAvailableStock
            )
        )
    ));

    let released = ReleaseStock::new(reservation_repo(&pool))
        .execute(ReleaseStockRequest {
            reservation_id: reservation.reservation.id(),
            quantity: 2,
            idempotency_key: Uuid::new_v4(),
        })
        .await
        .expect("partial release succeeds");
    assert_eq!(released.stock_level.on_hand_quantity(), 10);
    assert_eq!(released.stock_level.reserved_quantity(), 5);
    assert_eq!(released.reservation.released_quantity(), 2);
    assert!(released.movement.is_none());

    let fulfilled = FulfillStockReservation::new(reservation_repo(&pool))
        .execute(FulfillStockReservationRequest {
            reservation_id: reservation.reservation.id(),
            quantity: 3,
            idempotency_key: Uuid::new_v4(),
        })
        .await
        .expect("partial fulfillment succeeds");
    assert_eq!(fulfilled.stock_level.on_hand_quantity(), 7);
    assert_eq!(fulfilled.stock_level.reserved_quantity(), 2);
    assert_eq!(fulfilled.stock_level.available_quantity(), 5);
    assert_eq!(fulfilled.reservation.fulfilled_quantity(), 3);

    let movement = fulfilled
        .movement
        .expect("fulfillment creates real issue movement");
    assert_eq!(movement.quantity_delta(), -3);
    assert_eq!(movement.quantity_before(), 10);
    assert_eq!(movement.quantity_after(), 7);
    assert_eq!(movement.sequence(), 2);
    assert_eq!(
        movement.source().unwrap().source_type().as_str(),
        "stock_reservation"
    );
    assert_eq!(
        movement.source().unwrap().source_id(),
        reservation.reservation.id().value()
    );

    assert_eq!(
        count(
            &pool,
            "inventory_stock_movements",
            "inventory_item_id = $1",
            item.value()
        )
        .await,
        2
    );
    assert_eq!(
        count(
            &pool,
            "inventory_stock_reservation_events",
            "reservation_id = $1",
            reservation.reservation.id().value()
        )
        .await,
        3
    );
}

#[tokio::test]
async fn reservation_and_command_idempotency_replay_and_reject_changed_payloads() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    receive(&pool, item, warehouse, 12).await;

    let reserve_key = Uuid::new_v4();
    let request = reserve_request(item, warehouse, 8, reserve_key);
    let repository = reservation_repo(&pool);
    let created = ReserveStock::new(Arc::clone(&repository))
        .execute(request.clone())
        .await
        .expect("reservation creation");
    let replay = ReserveStock::new(Arc::clone(&repository))
        .execute(request)
        .await
        .expect("same reservation replays");
    assert!(!created.replayed);
    assert!(replay.replayed);
    assert_eq!(created.reservation.id(), replay.reservation.id());

    let conflict = ReserveStock::new(Arc::clone(&repository))
        .execute(reserve_request(item, warehouse, 7, reserve_key))
        .await;
    assert!(matches!(
        conflict,
        Err(
            byjens_shop::features::inventory::application::stock_reservation_commands::StockReservationCommandError::Repository(
                StockReservationRepositoryError::IdempotencyConflict
            )
        )
    ));

    let release_key = Uuid::new_v4();
    let release_request = ReleaseStockRequest {
        reservation_id: created.reservation.id(),
        quantity: 2,
        idempotency_key: release_key,
    };
    let released = ReleaseStock::new(Arc::clone(&repository))
        .execute(release_request.clone())
        .await
        .expect("release");
    let release_replay = ReleaseStock::new(Arc::clone(&repository))
        .execute(release_request)
        .await
        .expect("release replay");
    assert!(release_replay.replayed);
    assert_eq!(released.reservation.released_quantity(), 2);

    let fulfill_key = Uuid::new_v4();
    let fulfill_request = FulfillStockReservationRequest {
        reservation_id: created.reservation.id(),
        quantity: 3,
        idempotency_key: fulfill_key,
    };
    let fulfilled = FulfillStockReservation::new(Arc::clone(&repository))
        .execute(fulfill_request.clone())
        .await
        .expect("fulfillment");
    let fulfill_replay = FulfillStockReservation::new(repository)
        .execute(fulfill_request)
        .await
        .expect("fulfillment replay");
    assert!(fulfill_replay.replayed);
    assert_eq!(
        fulfilled.movement.unwrap().id(),
        fulfill_replay.movement.unwrap().id()
    );
}

#[tokio::test]
async fn competing_reservation_and_issue_cannot_oversell() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    receive(&pool, item, warehouse, 10).await;

    let reservation_repository = reservation_repo(&pool);
    let movement_repository = movement_repo(&pool);
    let reserve = ReserveStock::new(reservation_repository);
    let issue = IssueStock::new(movement_repository);

    let (reserve_result, issue_result) = tokio::join!(
        reserve.execute(reserve_request(item, warehouse, 7, Uuid::new_v4())),
        issue.execute(IssueStockRequest {
            inventory_item_id: item,
            warehouse_id: warehouse,
            quantity: 6,
            reason_code: None,
            idempotency_key: Uuid::new_v4(),
            source: None,
        })
    );

    assert_ne!(reserve_result.is_ok(), issue_result.is_ok());
    if let Err(error) = reserve_result {
        assert!(matches!(
            error,
            byjens_shop::features::inventory::application::stock_reservation_commands::StockReservationCommandError::Repository(
                StockReservationRepositoryError::InsufficientAvailableStock
            )
        ));
    }
    if let Err(error) = issue_result {
        assert!(matches!(
            error,
            byjens_shop::features::inventory::application::stock_movement_commands::StockMovementCommandError::Repository(
                StockMovementRepositoryError::InsufficientAvailableStock
            )
        ));
    }
}

#[tokio::test]
async fn failed_fulfillment_leaves_reservation_stock_and_ledger_unchanged() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    receive(&pool, item, warehouse, 10).await;
    let created = ReserveStock::new(reservation_repo(&pool))
        .execute(reserve_request(item, warehouse, 5, Uuid::new_v4()))
        .await
        .expect("reservation");

    let failed = FulfillStockReservation::new(reservation_repo(&pool))
        .execute(FulfillStockReservationRequest {
            reservation_id: created.reservation.id(),
            quantity: 6,
            idempotency_key: Uuid::new_v4(),
        })
        .await;
    assert!(matches!(
        failed,
        Err(
            byjens_shop::features::inventory::application::stock_reservation_commands::StockReservationCommandError::Repository(
                StockReservationRepositoryError::ReservationQuantityExceeded
            )
        )
    ));

    let mut conn = pool.get().await.expect("test connection");
    let row = sql_query(
        "SELECT on_hand_quantity, reserved_quantity FROM inventory_stock_levels WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<sql_types::Uuid, _>(item.value())
    .bind::<sql_types::Uuid, _>(warehouse.value())
    .get_result::<StockLevelCountRow>(&mut conn)
    .await
    .expect("stock level remains");
    assert_eq!(row.on_hand_quantity, 10);
    assert_eq!(row.reserved_quantity, 5);
    assert_eq!(
        count(
            &pool,
            "inventory_stock_movements",
            "inventory_item_id = $1",
            item.value()
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "inventory_stock_reservation_events",
            "reservation_id = $1",
            created.reservation.id().value()
        )
        .await,
        1
    );
}

#[derive(QueryableByName)]
struct StockLevelCountRow {
    #[diesel(sql_type = sql_types::BigInt)]
    on_hand_quantity: i64,
    #[diesel(sql_type = sql_types::BigInt)]
    reserved_quantity: i64,
}

#[tokio::test]
async fn reservation_queries_find_external_reference_and_return_ordered_event_history() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    receive(&pool, item, warehouse, 10).await;

    let request = reserve_request(item, warehouse, 6, Uuid::new_v4());
    let reference_id = request.reference_id;
    let created = ReserveStock::new(reservation_repo(&pool))
        .execute(request.clone())
        .await
        .expect("reservation creates");

    ReleaseStock::new(reservation_repo(&pool))
        .execute(ReleaseStockRequest {
            reservation_id: created.reservation.id(),
            quantity: 1,
            idempotency_key: Uuid::new_v4(),
        })
        .await
        .expect("partial release");

    let read_repository = PostgresStockReservationReadRepository::new(pool.clone());
    let by_reference = read_repository
        .list(StockReservationHistoryFilter {
            inventory_item_id: None,
            warehouse_id: None,
            reference_type: Some(request.reference_type.clone()),
            reference_id: Some(reference_id),
            status: Some(StockReservationStatus::Active),
            expires_from: None,
            expires_to: None,
            pagination: Pagination::new(Some(1), Some(10)),
        })
        .await
        .expect("lookup by external reference");
    assert_eq!(by_reference.total, 1);
    assert_eq!(by_reference.items[0].id(), created.reservation.id());
    assert_eq!(by_reference.items[0].remaining_quantity(), 5);

    let history = read_repository
        .list_events(created.reservation.id(), Pagination::new(Some(1), Some(10)))
        .await
        .expect("event history");
    assert_eq!(history.total, 2);
    assert_eq!(history.items[0].sequence, 1);
    assert_eq!(history.items[0].event_type, "reserved");
    assert_eq!(history.items[1].sequence, 2);
    assert_eq!(history.items[1].event_type, "partially_released");
    assert_eq!(history.items[1].remaining_quantity, 5);
}

#[derive(QueryableByName)]
struct ReservedQuantityRow {
    #[diesel(sql_type = sql_types::BigInt)]
    reserved_quantity: i64,
}

async fn reserved_quantity(
    pool: &byjens_shop::shared::database::DbPool,
    item: InventoryItemId,
    warehouse: WarehouseId,
) -> i64 {
    let mut connection = pool.get().await.expect("test connection");
    sql_query(
        "SELECT reserved_quantity FROM inventory_stock_levels WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<sql_types::Uuid, _>(item.value())
    .bind::<sql_types::Uuid, _>(warehouse.value())
    .get_result::<ReservedQuantityRow>(&mut connection)
    .await
    .expect("reserved quantity query")
    .reserved_quantity
}

#[tokio::test]
async fn due_reservations_expire_and_release_reserved_quantity_atomically() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    receive(&pool, item, warehouse, 9).await;

    let mut request = reserve_request(item, warehouse, 6, Uuid::new_v4());
    let deadline = Utc::now() + Duration::seconds(30);
    request.expires_at = Some(deadline);
    let created = ReserveStock::new(reservation_repo(&pool))
        .execute(request)
        .await
        .expect("reservation creates");
    assert_eq!(reserved_quantity(&pool, item, warehouse).await, 6);

    let repository = reservation_repo(&pool);
    let expiration_time = deadline + Duration::seconds(1);
    let first = ExpireDueStockReservations::new(Arc::clone(&repository))
        .execute(ExpireDueStockReservationsRequest {
            now: expiration_time,
            limit: 10,
        })
        .await
        .expect("due reservation expires");
    assert_eq!(first.expired_count, 1);
    assert_eq!(reserved_quantity(&pool, item, warehouse).await, 0);

    let retry = ExpireDueStockReservations::new(repository)
        .execute(ExpireDueStockReservationsRequest {
            now: expiration_time,
            limit: 10,
        })
        .await
        .expect("expiry retry");
    assert_eq!(retry.expired_count, 0);

    let read_repository = PostgresStockReservationReadRepository::new(pool.clone());
    let reservation = read_repository
        .find_by_id(created.reservation.id())
        .await
        .expect("reservation reloads");
    assert_eq!(reservation.status(), StockReservationStatus::Expired);
    assert_eq!(reservation.expired_quantity(), 6);
    assert_eq!(reservation.remaining_quantity(), 0);

    let events = read_repository
        .list_events(created.reservation.id(), Pagination::default())
        .await
        .expect("history loads");
    assert_eq!(events.total, 2);
    assert_eq!(events.items[1].event_type, "expired");
    assert_eq!(events.items[1].quantity, 6);
    assert_eq!(events.items[1].remaining_quantity, 0);
}

#[tokio::test]
async fn concurrent_expiry_workers_expire_a_reservation_only_once() {
    let pool = common::database::setup()
        .await
        .expect("guarded test database");
    let (item, warehouse) = fixture(&pool).await;
    receive(&pool, item, warehouse, 8).await;

    let mut request = reserve_request(item, warehouse, 5, Uuid::new_v4());
    let deadline = Utc::now() + Duration::seconds(30);
    request.expires_at = Some(deadline);
    let created = ReserveStock::new(reservation_repo(&pool))
        .execute(request)
        .await
        .expect("reservation creates");

    let repository = reservation_repo(&pool);
    let expiration_time = deadline + Duration::seconds(1);
    let left_worker = ExpireDueStockReservations::new(Arc::clone(&repository));
    let right_worker = ExpireDueStockReservations::new(repository);
    let (left, right) = tokio::join!(
        left_worker.execute(ExpireDueStockReservationsRequest {
            now: expiration_time,
            limit: 10,
        }),
        right_worker.execute(ExpireDueStockReservationsRequest {
            now: expiration_time,
            limit: 10,
        })
    );
    let left = left.expect("first worker succeeds");
    let right = right.expect("second worker succeeds");
    assert_eq!(left.expired_count + right.expired_count, 1);
    assert_eq!(reserved_quantity(&pool, item, warehouse).await, 0);

    let read_repository = PostgresStockReservationReadRepository::new(pool);
    let events = read_repository
        .list_events(created.reservation.id(), Pagination::default())
        .await
        .expect("history loads");
    assert_eq!(events.total, 2);
    assert_eq!(
        events
            .items
            .iter()
            .filter(|event| event.event_type == "expired")
            .count(),
        1
    );
}
