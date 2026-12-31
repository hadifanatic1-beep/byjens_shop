//! PostgreSQL integration tests for the Inventory sellable-item registry.
//!
//! These tests exercise the real Inventory repository and composition adapter
//! against the guarded shared test database. Every row uses fresh UUIDs and
//! is explicitly removed after assertions; retirement itself preserves
//! the Inventory item and its stock history.

mod common;

use std::sync::Arc;

use byjens_shop::{
    features::inventory::{
        application::ports::{InventoryRepository, InventoryRepositoryError},
        domain::{InventoryItem, InventoryItemId},
        infrastructure::persistence::PostgresInventoryRepository,
    },
    integrations::sellable_item::{
        InventorySellableItemAdapter, SellableItemLifecycleEvent, SellableItemReference,
        SellableItemRegistry, SellableItemTransition,
    },
    shared::database::DbPool,
};
use chrono::Utc;
use diesel::{prelude::*, sql_query, sql_types};
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = sql_types::BigInt)]
    count: i64,
}

fn reference() -> SellableItemReference {
    SellableItemReference::from_uuid(Uuid::new_v4())
}

async fn inventory_item_count(pool: &DbPool, reference: SellableItemReference) -> i64 {
    let mut connection = pool.get().await.expect("test database connection");
    sql_query("SELECT count(*)::BIGINT AS count FROM inventory_items WHERE sellable_item_id = $1")
        .bind::<sql_types::Uuid, _>(reference.value())
        .get_result::<CountRow>(&mut connection)
        .await
        .expect("inventory item count query")
        .count
}

async fn inventory_item_status(pool: &DbPool, reference: SellableItemReference) -> String {
    #[derive(QueryableByName)]
    struct StatusRow {
        #[diesel(sql_type = sql_types::Text)]
        status: String,
    }
    let mut connection = pool.get().await.expect("test database connection");
    sql_query("SELECT status FROM inventory_items WHERE sellable_item_id = $1")
        .bind::<sql_types::Uuid, _>(reference.value())
        .get_result::<StatusRow>(&mut connection)
        .await
        .expect("inventory item status query")
        .status
}

async fn stock_level_count(pool: &DbPool, inventory_item_id: Uuid) -> i64 {
    let mut connection = pool.get().await.expect("test database connection");
    sql_query(
        "SELECT count(*)::BIGINT AS count FROM inventory_stock_levels WHERE inventory_item_id = $1",
    )
    .bind::<sql_types::Uuid, _>(inventory_item_id)
    .get_result::<CountRow>(&mut connection)
    .await
    .expect("stock level count query")
    .count
}

async fn cleanup(pool: &DbPool, reference: SellableItemReference, warehouse_id: Option<Uuid>) {
    let mut connection = pool.get().await.expect("test database connection");

    // Test-only fixture cleanup: production history is append-only and is never
    // deleted. Disable the row trigger transactionally so the test can remove
    // the complete fixture, then restore it before leaving the transaction.
    connection
        .transaction::<(), diesel::result::Error, _>(async |connection| {
            sql_query(
                "ALTER TABLE inventory_stock_movements
                 DISABLE TRIGGER trg_inventory_stock_movements_immutable",
            )
            .execute(connection)
            .await?;

            sql_query(
                "DELETE FROM inventory_stock_movements
                 WHERE inventory_item_id IN (
                     SELECT id FROM inventory_items WHERE sellable_item_id = $1
                 )",
            )
            .bind::<sql_types::Uuid, _>(reference.value())
            .execute(connection)
            .await?;

            sql_query(
                "ALTER TABLE inventory_stock_movements
                 ENABLE TRIGGER trg_inventory_stock_movements_immutable",
            )
            .execute(connection)
            .await?;

            Ok(())
        })
        .await
        .expect("test-only movement history cleanup");

    sql_query(
        "DELETE FROM inventory_stock_levels          WHERE inventory_item_id IN (              SELECT id FROM inventory_items WHERE sellable_item_id = $1          )",
    )
    .bind::<sql_types::Uuid, _>(reference.value())
    .execute(&mut connection)
    .await
    .expect("stock level cleanup");

    sql_query("DELETE FROM inventory_items WHERE sellable_item_id = $1")
        .bind::<sql_types::Uuid, _>(reference.value())
        .execute(&mut connection)
        .await
        .expect("inventory item cleanup");

    if let Some(warehouse_id) = warehouse_id {
        sql_query("DELETE FROM warehouses WHERE id = $1")
            .bind::<sql_types::Uuid, _>(warehouse_id)
            .execute(&mut connection)
            .await
            .expect("warehouse cleanup");
    }
}

#[tokio::test]
async fn registration_persists_one_inventory_item_and_is_idempotent() {
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository = Arc::new(PostgresInventoryRepository::new(pool.clone()));
    let adapter = InventorySellableItemAdapter::new(repository.clone());
    let reference = reference();

    adapter
        .register(reference)
        .await
        .expect("first registration");
    adapter
        .register(reference)
        .await
        .expect("repeat registration");

    assert_eq!(inventory_item_count(&pool, reference).await, 1);

    cleanup(&pool, reference, None).await;
}

#[tokio::test]
async fn concurrent_registration_keeps_exactly_one_inventory_item() {
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository: Arc<dyn InventoryRepository> =
        Arc::new(PostgresInventoryRepository::new(pool.clone()));
    let adapter = InventorySellableItemAdapter::new(repository);
    let reference = reference();

    let (first, second) = tokio::join!(adapter.register(reference), adapter.register(reference));

    first.expect("first concurrent registration succeeds");
    second.expect("second concurrent registration is idempotent");
    assert_eq!(inventory_item_count(&pool, reference).await, 1);

    cleanup(&pool, reference, None).await;
}

#[tokio::test]
async fn repository_maps_duplicate_sellable_identity_to_domain_error() {
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository = PostgresInventoryRepository::new(pool.clone());
    let reference = reference();

    let first = InventoryItem::create(InventoryItemId::new(), reference, Utc::now());
    repository
        .register_inventory_item(first)
        .await
        .expect("first inventory item registration");

    let duplicate = InventoryItem::create(InventoryItemId::new(), reference, Utc::now());
    let result = repository.register_inventory_item(duplicate).await;

    assert!(matches!(
        result,
        Err(InventoryRepositoryError::SellableItemAlreadyRegistered)
    ));
    assert_eq!(inventory_item_count(&pool, reference).await, 1);

    cleanup(&pool, reference, None).await;
}

#[tokio::test]
async fn retirement_preserves_registration_and_is_idempotent() {
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository = Arc::new(PostgresInventoryRepository::new(pool.clone()));
    let adapter = InventorySellableItemAdapter::new(repository);
    let reference = reference();

    adapter.register(reference).await.expect("registration");
    adapter.unregister(reference).await.expect("retirement");
    adapter
        .unregister(reference)
        .await
        .expect("repeated retirement");

    assert_eq!(inventory_item_count(&pool, reference).await, 1);
    assert_eq!(inventory_item_status(&pool, reference).await, "retired");

    cleanup(&pool, reference, None).await;
}

#[tokio::test]
async fn retirement_preserves_existing_stock_and_stale_registration_cannot_reactivate() {
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository = Arc::new(PostgresInventoryRepository::new(pool.clone()));
    let adapter = InventorySellableItemAdapter::new(repository.clone());
    let reference = reference();
    let warehouse_id = Uuid::new_v4();

    adapter.register(reference).await.expect("registration");

    let inventory_item = repository
        .find_inventory_item_by_sellable_item(reference)
        .await
        .expect("inventory item lookup")
        .expect("registered inventory item exists");

    let mut connection = pool.get().await.expect("test database connection");
    sql_query(
        "INSERT INTO warehouses          (id, code, name, status, created_at, updated_at)          VALUES ($1, $2, 'Integration Test Warehouse', 'active', now(), now())",
    )
    .bind::<sql_types::Uuid, _>(warehouse_id)
    .bind::<sql_types::Text, _>(format!(
        "T-{}",
        Uuid::new_v4().simple().to_string().to_ascii_uppercase()[..24].to_owned()
    ))
    .execute(&mut connection)
    .await
    .expect("warehouse insert");

    connection
        .transaction::<(), diesel::result::Error, _>(async |connection| {
            sql_query(
                "INSERT INTO inventory_stock_levels
                 (inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, updated_at)
                 VALUES ($1, $2, 0, 0, now())",
            )
            .bind::<sql_types::Uuid, _>(inventory_item.id().value())
            .bind::<sql_types::Uuid, _>(warehouse_id)
            .execute(connection)
            .await?;

            sql_query(
                "INSERT INTO inventory_stock_movements
                 (id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta,
                  quantity_before, quantity_after, reason_code, idempotency_key, recorded_at)
                 VALUES ($1, $2, $3, 1, 'opening_balance', 8, 0, 8,
                         'opening_balance', $4, now())",
            )
            .bind::<sql_types::Uuid, _>(Uuid::new_v4())
            .bind::<sql_types::Uuid, _>(inventory_item.id().value())
            .bind::<sql_types::Uuid, _>(warehouse_id)
            .bind::<sql_types::Uuid, _>(Uuid::new_v4())
            .execute(connection)
            .await?;

            sql_query(
                "UPDATE inventory_stock_levels
                 SET on_hand_quantity = 8, reserved_quantity = 2,
                     last_movement_sequence = 1, updated_at = now()
                 WHERE inventory_item_id = $1 AND warehouse_id = $2",
            )
            .bind::<sql_types::Uuid, _>(inventory_item.id().value())
            .bind::<sql_types::Uuid, _>(warehouse_id)
            .execute(connection)
            .await?;

            Ok(())
        })
        .await
        .expect("stock level and opening movement commit together");
    drop(connection);

    adapter.unregister(reference).await.expect("retirement");
    adapter
        .register(reference)
        .await
        .expect("stale registration is idempotent");

    assert_eq!(inventory_item_count(&pool, reference).await, 1);
    assert_eq!(inventory_item_status(&pool, reference).await, "retired");
    assert_eq!(
        stock_level_count(&pool, inventory_item.id().value()).await,
        1
    );

    cleanup(&pool, reference, Some(warehouse_id)).await;
}

#[tokio::test]
async fn retired_event_arriving_first_creates_tombstone_and_stale_registration_cannot_reactivate() {
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository = PostgresInventoryRepository::new(pool.clone());
    let reference = reference();
    let now = Utc::now();

    repository
        .apply_lifecycle_event(SellableItemLifecycleEvent {
            event_id: Uuid::new_v4(),
            reference,
            revision: 2,
            transition: SellableItemTransition::Retired,
            schema_version: 1,
            occurred_at: now,
        })
        .await
        .expect("retirement tombstone");
    repository
        .apply_lifecycle_event(SellableItemLifecycleEvent {
            event_id: Uuid::new_v4(),
            reference,
            revision: 1,
            transition: SellableItemTransition::Registered,
            schema_version: 1,
            occurred_at: now,
        })
        .await
        .expect("stale registration is ignored");

    assert_eq!(inventory_item_count(&pool, reference).await, 1);
    assert_eq!(inventory_item_status(&pool, reference).await, "retired");
    cleanup(&pool, reference, None).await;
}

#[tokio::test]
async fn duplicate_event_id_is_applied_only_once() {
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository = PostgresInventoryRepository::new(pool.clone());
    let reference = reference();
    let event = SellableItemLifecycleEvent {
        event_id: Uuid::new_v4(),
        reference,
        revision: 1,
        transition: SellableItemTransition::Registered,
        schema_version: 1,
        occurred_at: Utc::now(),
    };

    repository
        .apply_lifecycle_event(event.clone())
        .await
        .expect("first delivery");
    repository
        .apply_lifecycle_event(event)
        .await
        .expect("duplicate delivery");

    assert_eq!(inventory_item_count(&pool, reference).await, 1);
    assert_eq!(inventory_item_status(&pool, reference).await, "active");
    cleanup(&pool, reference, None).await;
}

#[tokio::test]
async fn reconciliation_repairs_missing_or_behind_inventory_lifecycle_state() {
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository = PostgresInventoryRepository::new(pool.clone());
    let reference = reference();
    let now = Utc::now();

    repository
        .apply_lifecycle_event(SellableItemLifecycleEvent {
            event_id: Uuid::new_v4(),
            reference,
            revision: 1,
            transition: SellableItemTransition::Registered,
            schema_version: 1,
            occurred_at: now,
        })
        .await
        .expect("initial registration");

    repository
        .reconcile_lifecycle_event(SellableItemLifecycleEvent {
            event_id: Uuid::new_v4(),
            reference,
            revision: 2,
            transition: SellableItemTransition::Retired,
            schema_version: 1,
            occurred_at: now,
        })
        .await
        .expect("reconciliation applies newer durable snapshot");

    repository
        .reconcile_lifecycle_event(SellableItemLifecycleEvent {
            event_id: Uuid::new_v4(),
            reference,
            revision: 1,
            transition: SellableItemTransition::Registered,
            schema_version: 1,
            occurred_at: now,
        })
        .await
        .expect("stale reconciliation is harmless");

    assert_eq!(inventory_item_count(&pool, reference).await, 1);
    assert_eq!(inventory_item_status(&pool, reference).await, "retired");
    cleanup(&pool, reference, None).await;
}
