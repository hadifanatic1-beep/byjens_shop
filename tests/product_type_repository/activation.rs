//! Deterministic concurrency proofs for atomic product type
//! activation: validation runs inside the activation transaction
//! (product type row lock, then linked attribute row locks), so
//! activation serializes against concurrent attribute lifecycle
//! changes and attach/detach instead of validating a stale
//! preloaded link list.

use std::sync::Arc;
use std::time::Duration;

use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;

use byjens_shop::{
    features::{
        attribute::infrastructure::persistence::PostgresAttributeRepository,
        product_type::{
            application::{
                ActivateProductType, ActivateProductTypeCommand, ActivateProductTypeError,
                ports::ProductTypeRepository,
            },
            domain::ProductTypeStatus,
            infrastructure::persistence::PostgresProductTypeRepository,
        },
    },
    shared::database::DbPool,
};

use crate::common::{
    database,
    fixtures::{AttributeFixtures, ProductTypeFixtures},
};

fn activation_use_case(repository: &PostgresProductTypeRepository) -> Arc<ActivateProductType> {
    Arc::new(ActivateProductType::new(Arc::new(repository.clone())))
}

#[derive(diesel::QueryableByName)]
struct CountRow {
    #[diesel(sql_type = diesel::sql_types::BigInt)]
    count: i64,
}

#[derive(diesel::QueryableByName)]
struct PidRow {
    #[diesel(sql_type = diesel::sql_types::Integer)]
    pid: i32,
}

/// Waits until PostgreSQL itself reports a session blocked on a
/// lock held by `blocker_pid` while running a query against
/// `relation` (the quoted table name appears in the waiting
/// query text). Polling `pg_stat_activity` proves the activation
/// transaction actually reached PostgreSQL and is waiting on the
/// intended row lock — unlike a fixed sleep, which can pass
/// before the spawned task is even scheduled. Returns `false`
/// on timeout so the caller can release the blocker and clean
/// up before failing the assertion.
async fn wait_for_lock_waiter(pool: &DbPool, blocker_pid: i32, relation: &str) -> bool {
    let pattern = format!("%\"{relation}\"%");
    let deadline = std::time::Instant::now() + Duration::from_secs(10);

    loop {
        let Ok(mut conn) = pool.get().await else {
            return false;
        };
        let waiting = sql_query(
            "SELECT count(*) AS count FROM pg_stat_activity \
             WHERE wait_event_type = 'Lock' \
               AND $1 = ANY (pg_blocking_pids(pid)) \
               AND query LIKE $2",
        )
        .bind::<sql_types::Integer, _>(blocker_pid)
        .bind::<sql_types::Text, _>(&pattern)
        .get_result::<CountRow>(&mut conn)
        .await;

        if matches!(waiting, Ok(row) if row.count > 0) {
            return true;
        }

        if std::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn activation_waits_for_attribute_archive_and_then_rejects() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");
    let attribute = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("active attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), attribute.id(), true, false)
        .await
        .expect("required attribute attaches");

    // Hold the attribute row lock and archive the attribute in an
    // uncommitted transaction: activation must wait for the
    // attribute lock, then observe the archived status.
    let mut blocker = pool.get().await.expect("blocker connection");
    let blocker_pid = sql_query("SELECT pg_backend_pid() AS pid")
        .get_result::<PidRow>(&mut blocker)
        .await
        .expect("blocker pid loads")
        .pid;
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    sql_query("SELECT id FROM attributes WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(attribute.id().value())
        .execute(&mut blocker)
        .await
        .expect("attribute row locked");
    sql_query("UPDATE attributes SET status = 'archived' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(attribute.id().value())
        .execute(&mut blocker)
        .await
        .expect("attribute archived in blocker");

    let use_case = activation_use_case(&product_type_repository);
    let product_type_id = product_type.id();
    let mut activation = tokio::spawn(async move {
        use_case
            .execute(ActivateProductTypeCommand { product_type_id })
            .await
    });

    // Deterministic synchronization: wait until PostgreSQL
    // reports the activation session blocked on the attribute
    // row lock held by the blocker (`pg_stat_activity`), instead
    // of inferring the wait from elapsed time.
    let blocked_on_attribute_lock = wait_for_lock_waiter(&pool, blocker_pid, "attributes").await;
    if blocked_on_attribute_lock {
        assert!(
            !activation.is_finished(),
            "a task observed waiting on the attribute lock cannot finish before the blocker commits"
        );
    }

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    // Borrow the handle so a timeout does not detach the task:
    // on expiry, abort it and await its termination before
    // reading final state or cleaning up fixtures.
    let mut activation_result = None;
    match tokio::time::timeout(Duration::from_secs(15), &mut activation).await {
        Ok(joined) => activation_result = Some(joined),
        Err(_elapsed) => {
            activation.abort();
            let _ = (&mut activation).await;
        }
    }

    let stored = product_type_repository
        .find_by_id(product_type.id())
        .await
        .expect("product type loads")
        .expect("product type exists");

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");

    assert!(
        blocked_on_attribute_lock,
        "activation never reached a Lock wait on the attribute row"
    );
    let result = activation_result
        .expect("activation completed within the timeout after the blocker commits")
        .expect("activation task completes")
        .expect_err("activation observing the archive must fail");
    assert!(
        matches!(result, ActivateProductTypeError::LinkedAttributeNotActive),
        "expected LinkedAttributeNotActive, got {result:?}"
    );
    assert_eq!(stored.status(), ProductTypeStatus::Draft);
}

#[tokio::test]
async fn activation_serializes_with_concurrent_attach_of_draft_required_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");
    // Draft attribute (the fixture creates without activation).
    let draft_attribute = attribute_fixtures
        .create_attribute()
        .await
        .expect("draft attribute creates");

    // Hold the product type row lock and attach the draft
    // attribute as required inside the uncommitted transaction:
    // activation must wait, then validate against the committed
    // link set — which now includes the draft required link —
    // instead of activating from a stale empty link list.
    let mut blocker = pool.get().await.expect("blocker connection");
    let blocker_pid = sql_query("SELECT pg_backend_pid() AS pid")
        .get_result::<PidRow>(&mut blocker)
        .await
        .expect("blocker pid loads")
        .pid;
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    sql_query("SELECT id FROM product_types WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(product_type.id().value())
        .execute(&mut blocker)
        .await
        .expect("product type row locked");
    sql_query(
        "INSERT INTO product_type_attributes \
         (product_type_id, attribute_id, created_at, is_required, is_variant_axis) \
         VALUES ($1, $2, now(), true, false)",
    )
    .bind::<sql_types::Uuid, _>(product_type.id().value())
    .bind::<sql_types::Uuid, _>(draft_attribute.id().value())
    .execute(&mut blocker)
    .await
    .expect("draft required link inserted in blocker");

    let use_case = activation_use_case(&product_type_repository);
    let product_type_id = product_type.id();
    let mut activation = tokio::spawn(async move {
        use_case
            .execute(ActivateProductTypeCommand { product_type_id })
            .await
    });

    // Deterministic synchronization: wait until PostgreSQL
    // reports the activation session blocked on the product type
    // row lock held by the blocker (`pg_stat_activity`), instead
    // of inferring the wait from elapsed time.
    let blocked_on_type_lock = wait_for_lock_waiter(&pool, blocker_pid, "product_types").await;
    if blocked_on_type_lock {
        assert!(
            !activation.is_finished(),
            "a task observed waiting on the product type lock cannot finish before the blocker commits"
        );
    }

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    // Borrow the handle so a timeout does not detach the task:
    // on expiry, abort it and await its termination before
    // reading final state or cleaning up fixtures.
    let mut activation_result = None;
    match tokio::time::timeout(Duration::from_secs(15), &mut activation).await {
        Ok(joined) => activation_result = Some(joined),
        Err(_elapsed) => {
            activation.abort();
            let _ = (&mut activation).await;
        }
    }

    let stored = product_type_repository
        .find_by_id(product_type.id())
        .await
        .expect("product type loads")
        .expect("product type exists");

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");

    assert!(
        blocked_on_type_lock,
        "activation never reached a Lock wait on the product type row"
    );
    let result = activation_result
        .expect("activation completed within the timeout after the blocker commits")
        .expect("activation task completes")
        .expect_err("activation seeing the committed draft link must fail");
    assert!(
        matches!(result, ActivateProductTypeError::LinkedAttributeNotActive),
        "expected LinkedAttributeNotActive, got {result:?}"
    );
    assert_eq!(stored.status(), ProductTypeStatus::Draft);
}

#[tokio::test]
async fn activation_succeeds_when_required_and_axis_attributes_are_valid() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");
    let required = attribute_fixtures
        .create_active_text_attribute()
        .await
        .expect("active required attribute creates");
    let (axis, _options) = attribute_fixtures
        .create_active_select_attribute()
        .await
        .expect("active select axis creates");

    product_type_repository
        .attach_attribute(product_type.id(), required.id(), true, false)
        .await
        .expect("required attribute attaches");
    product_type_repository
        .attach_attribute(product_type.id(), axis.id(), false, true)
        .await
        .expect("axis attribute attaches");

    activation_use_case(&product_type_repository)
        .execute(ActivateProductTypeCommand {
            product_type_id: product_type.id(),
        })
        .await
        .expect("activation succeeds with valid links");

    let stored = product_type_repository
        .find_by_id(product_type.id())
        .await
        .expect("product type loads")
        .expect("product type exists");
    assert_eq!(stored.status(), ProductTypeStatus::Active);

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn activation_allows_optional_non_axis_draft_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut product_type_fixtures =
        ProductTypeFixtures::new(&product_type_repository, pool.clone());
    let mut attribute_fixtures = AttributeFixtures::new(&attribute_repository, pool.clone());

    let product_type = product_type_fixtures
        .create_product_type()
        .await
        .expect("draft product type creates");
    let optional_draft = attribute_fixtures
        .create_attribute()
        .await
        .expect("draft attribute creates");

    product_type_repository
        .attach_attribute(product_type.id(), optional_draft.id(), false, false)
        .await
        .expect("optional draft attribute attaches");

    activation_use_case(&product_type_repository)
        .execute(ActivateProductTypeCommand {
            product_type_id: product_type.id(),
        })
        .await
        .expect("optional non-axis draft does not block activation");

    let stored = product_type_repository
        .find_by_id(product_type.id())
        .await
        .expect("product type loads")
        .expect("product type exists");
    assert_eq!(stored.status(), ProductTypeStatus::Active);

    product_type_fixtures.cleanup().await.expect("cleanup");
    attribute_fixtures.cleanup().await.expect("cleanup");
}
