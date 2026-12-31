mod common;

static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

use std::sync::Arc;

use chrono::Utc;
use diesel::{
    prelude::*,
    sql_query,
    sql_types::{BigInt, Jsonb, Timestamptz, Uuid as SqlUuid},
};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use byjens_shop::{
    app::sellable_item_lifecycle_relay::{
        acknowledge_sellable_item_lifecycle_event, dispatch_sellable_item_lifecycle_batch,
        reconcile_sellable_item_lifecycle_snapshots, report_sellable_item_lifecycle_outbox_health,
    },
    features::inventory::{
        application::ports::InventoryRepository, infrastructure::PostgresInventoryRepository,
    },
    integrations::sellable_item::{
        InventorySellableItemAdapter, SellableItemLifecycleEvent, SellableItemReference,
        SellableItemTransition,
    },
    shared::database::DbPool,
};

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = BigInt)]
    count: i64,
}

async fn count(pool: &DbPool, query: &str, id: Uuid) -> i64 {
    let mut conn = pool.get().await.expect("test database connection");
    sql_query(query)
        .bind::<SqlUuid, _>(id)
        .get_result::<CountRow>(&mut conn)
        .await
        .expect("count query")
        .count
}

#[tokio::test]
async fn relay_redelivery_after_inventory_commit_is_idempotent() {
    let _guard = TEST_LOCK.lock().await;
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let reference = SellableItemReference::from_uuid(Uuid::new_v4());
    let event = SellableItemLifecycleEvent {
        event_id: Uuid::new_v4(),
        reference,
        revision: 1,
        transition: SellableItemTransition::Registered,
        schema_version: 1,
        occurred_at: Utc::now(),
    };
    let payload = serde_json::to_value(&event).expect("serialize lifecycle event");

    {
        let mut conn = pool.get().await.expect("test database connection");
        sql_query(
            r#"
            INSERT INTO product_sellable_item_outbox
                (id, subject_id, subject_revision, event_type, schema_version,
                 payload, occurred_at, available_at, attempts)
            VALUES ($1, $2, 1, 'sellable_item.registered', 1, $3, $4,
                    NOW() - INTERVAL '100 years', 0)
            "#,
        )
        .bind::<SqlUuid, _>(event.event_id)
        .bind::<SqlUuid, _>(reference.value())
        .bind::<Jsonb, _>(payload)
        .bind::<Timestamptz, _>(event.occurred_at)
        .execute(&mut conn)
        .await
        .expect("insert outbox event");
    }

    let inventory_repository: Arc<dyn InventoryRepository> =
        Arc::new(PostgresInventoryRepository::new(pool.clone()));
    let dispatcher = InventorySellableItemAdapter::new(inventory_repository);

    dispatch_sellable_item_lifecycle_batch(&pool, &dispatcher)
        .await
        .expect("first relay delivery");

    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM inventory_items WHERE sellable_item_id = $1",
            reference.value(),
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM inventory_lifecycle_inbox WHERE event_id = $1",
            event.event_id,
        )
        .await,
        1
    );

    // Simulate a worker crash after Inventory committed but before Product
    // could durably retain the acknowledgement.
    {
        let mut conn = pool.get().await.expect("test database connection");
        sql_query(
            "UPDATE product_sellable_item_outbox
             SET delivered_at = NULL, available_at = NOW() - INTERVAL '100 years',
                 attempts = 0, claimed_until = NULL, claim_token = NULL
             WHERE id = $1",
        )
        .bind::<SqlUuid, _>(event.event_id)
        .execute(&mut conn)
        .await
        .expect("make event available for redelivery");
    }

    dispatch_sellable_item_lifecycle_batch(&pool, &dispatcher)
        .await
        .expect("redelivery");
    report_sellable_item_lifecycle_outbox_health(&pool)
        .await
        .expect("outbox health report");

    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM inventory_items WHERE sellable_item_id = $1",
            reference.value(),
        )
        .await,
        1,
        "redelivery must not create a second InventoryItem"
    );
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM inventory_lifecycle_inbox WHERE event_id = $1",
            event.event_id,
        )
        .await,
        1,
        "the inbox deduplicates the original event ID"
    );
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM product_sellable_item_outbox WHERE id = $1 AND delivered_at IS NOT NULL",
            event.event_id,
        )
        .await,
        1,
        "the second delivery acknowledges the outbox row"
    );

    let mut conn = pool.get().await.expect("test database connection");
    sql_query("DELETE FROM inventory_items WHERE sellable_item_id = $1")
        .bind::<SqlUuid, _>(reference.value())
        .execute(&mut conn)
        .await
        .expect("cleanup inventory item");
    sql_query("DELETE FROM inventory_lifecycle_inbox WHERE event_id = $1")
        .bind::<SqlUuid, _>(event.event_id)
        .execute(&mut conn)
        .await
        .expect("cleanup inbox row");
    sql_query("DELETE FROM product_sellable_item_outbox WHERE id = $1")
        .bind::<SqlUuid, _>(event.event_id)
        .execute(&mut conn)
        .await
        .expect("cleanup outbox row");
}

#[tokio::test]
async fn stale_claim_token_cannot_acknowledge_a_reclaimed_event() {
    let _guard = TEST_LOCK.lock().await;
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let reference = SellableItemReference::from_uuid(Uuid::new_v4());
    let event = SellableItemLifecycleEvent {
        event_id: Uuid::new_v4(),
        reference,
        revision: 1,
        transition: SellableItemTransition::Registered,
        schema_version: 1,
        occurred_at: Utc::now(),
    };
    let payload = serde_json::to_value(&event).expect("serialize lifecycle event");
    let current_claim_token = Uuid::new_v4();
    let stale_claim_token = Uuid::new_v4();

    {
        let mut conn = pool.get().await.expect("test database connection");
        sql_query(
            r#"
            INSERT INTO product_sellable_item_outbox
                (id, subject_id, subject_revision, event_type, schema_version,
                 payload, occurred_at, available_at, attempts, claimed_until, claim_token)
            VALUES ($1, $2, 1, 'sellable_item.registered', 1, $3, $4,
                    NOW(), 1, NOW() + INTERVAL '5 minutes', $5)
            "#,
        )
        .bind::<SqlUuid, _>(event.event_id)
        .bind::<SqlUuid, _>(reference.value())
        .bind::<Jsonb, _>(payload)
        .bind::<Timestamptz, _>(event.occurred_at)
        .bind::<SqlUuid, _>(current_claim_token)
        .execute(&mut conn)
        .await
        .expect("insert claimed outbox event");
    }

    acknowledge_sellable_item_lifecycle_event(&pool, event.event_id, stale_claim_token)
        .await
        .expect("stale acknowledgement is harmless");
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM product_sellable_item_outbox WHERE id = $1 AND delivered_at IS NULL AND claim_token IS NOT NULL",
            event.event_id,
        )
        .await,
        1,
        "a stale worker cannot acknowledge a newer claim"
    );

    acknowledge_sellable_item_lifecycle_event(&pool, event.event_id, current_claim_token)
        .await
        .expect("current claim acknowledges event");
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM product_sellable_item_outbox WHERE id = $1 AND delivered_at IS NOT NULL",
            event.event_id,
        )
        .await,
        1
    );

    let mut conn = pool.get().await.expect("test database connection");
    sql_query("DELETE FROM product_sellable_item_outbox WHERE id = $1")
        .bind::<SqlUuid, _>(event.event_id)
        .execute(&mut conn)
        .await
        .expect("cleanup outbox row");
}

#[tokio::test]
async fn reconciliation_restores_a_missing_inventory_tombstone_from_delivered_outbox_fact() {
    let _guard = TEST_LOCK.lock().await;
    let pool = common::database::setup()
        .await
        .expect("connect to guarded test database");
    let repository = PostgresInventoryRepository::new(pool.clone());
    let reference = SellableItemReference::from_uuid(Uuid::new_v4());
    let event = SellableItemLifecycleEvent {
        event_id: Uuid::new_v4(),
        reference,
        revision: 2,
        transition: SellableItemTransition::Retired,
        schema_version: 1,
        occurred_at: Utc::now(),
    };
    let payload = serde_json::to_value(&event).expect("serialize lifecycle event");

    {
        let mut conn = pool.get().await.expect("test database connection");
        sql_query(
            r#"
            INSERT INTO product_sellable_item_outbox
                (id, subject_id, subject_revision, event_type, schema_version,
                 payload, occurred_at, available_at, attempts, delivered_at)
            VALUES ($1, $2, 2, 'sellable_item.retired', 1, $3, $4, NOW(), 1, NOW())
            "#,
        )
        .bind::<SqlUuid, _>(event.event_id)
        .bind::<SqlUuid, _>(reference.value())
        .bind::<Jsonb, _>(payload)
        .bind::<Timestamptz, _>(event.occurred_at)
        .execute(&mut conn)
        .await
        .expect("insert delivered retirement fact");
    }

    let (checked, repaired) = reconcile_sellable_item_lifecycle_snapshots(&pool, &repository)
        .await
        .expect("reconciliation pass");
    assert!(checked >= 1);
    assert_eq!(repaired, 1);
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM inventory_items WHERE sellable_item_id = $1 AND status = 'retired' AND lifecycle_revision = 2",
            reference.value(),
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &pool,
            "SELECT COUNT(*)::BIGINT AS count FROM inventory_lifecycle_inbox WHERE event_id = $1",
            event.event_id,
        )
        .await,
        0,
        "snapshot reconciliation is distinct from inbox delivery"
    );

    let (checked, repaired) = reconcile_sellable_item_lifecycle_snapshots(&pool, &repository)
        .await
        .expect("idempotent reconciliation pass");
    assert!(checked >= 1);
    assert_eq!(repaired, 0);

    let mut conn = pool.get().await.expect("test database connection");
    sql_query("DELETE FROM inventory_items WHERE sellable_item_id = $1")
        .bind::<SqlUuid, _>(reference.value())
        .execute(&mut conn)
        .await
        .expect("cleanup inventory tombstone");
    sql_query("DELETE FROM product_sellable_item_outbox WHERE id = $1")
        .bind::<SqlUuid, _>(event.event_id)
        .execute(&mut conn)
        .await
        .expect("cleanup outbox row");
}
