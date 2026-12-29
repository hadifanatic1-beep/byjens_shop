//! Deterministic concurrency proofs for the transactional
//! revalidation in product creation (§1 product-type lock, §2
//! attribute lifecycle): a raw transaction holds the row lock
//! first, the insert must demonstrably wait, and after the
//! blocker commits a status change the insert must observe it
//! and fail — never commit against the stale configuration.

use std::time::Duration;

use chrono::Utc;
use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use byjens_shop::features::{
    attribute::infrastructure::persistence::PostgresAttributeRepository,
    product::{
        application::ports::{ProductRepository, ProductRepositoryError, ProductVariantRepository},
        domain::{
            Product, ProductAttributeValue, ProductId, ProductVariant, ProductVariantId,
            VariantAttributeOption,
        },
        infrastructure::persistence::{
            PostgresProductRepository, PostgresProductVariantRepository,
        },
    },
    product_type::{
        application::ports::ProductTypeRepository,
        infrastructure::persistence::PostgresProductTypeRepository,
    },
};

use crate::common::{database, fixtures::ProductFixtures};

fn second_product(
    product_type_id: byjens_shop::shared::kernel::ProductTypeId,
    value: ProductAttributeValue,
) -> Product {
    let unique_id = Uuid::new_v4().simple().to_string();

    let mut product = Product::create(
        ProductId::new(),
        format!("محصول آزمایشی {unique_id}"),
        format!("Test Product {unique_id}"),
        format!("test-product-{unique_id}"),
        None,
        product_type_id,
        Utc::now(),
    )
    .expect("product creates");

    product
        .add_attribute_value(value)
        .expect("attribute value attaches");

    product
}

#[tokio::test]
async fn insert_waits_on_product_type_lock_and_rejects_archived_type() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let attribute = fixtures
        .create_text_attribute()
        .await
        .expect("active text attribute creates");
    let value = ProductAttributeValue::with_value(attribute.id(), "متن آزمایشی")
        .expect("text value builds");

    let existing = fixtures
        .create_product_with_values(vec![value.clone()])
        .await
        .expect("fixture product creates");
    let product_type_id = existing.product_type_id();

    // Hold the product type row lock and archive the type inside
    // the transaction (uncommitted until the insert is observed
    // waiting).
    let mut blocker = pool.get().await.expect("blocker connection");
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    sql_query("SELECT id FROM product_types WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(product_type_id.value())
        .execute(&mut blocker)
        .await
        .expect("product type row locked");
    sql_query("UPDATE product_types SET status = 'archived' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_type_id.value())
        .execute(&mut blocker)
        .await
        .expect("product type archived in blocker transaction");

    let candidate = second_product(product_type_id, value.clone());
    let insert_repository = product_repository.clone();
    let insert_handle = tokio::spawn(async move { insert_repository.insert(candidate).await });

    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !insert_handle.is_finished(),
        "product insert must wait on the product type row lock"
    );

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    let result = insert_handle.await.expect("insert task completes");
    assert!(
        matches!(result, Err(ProductRepositoryError::ProductTypeNotActive)),
        "insert against an archived type must fail under the lock, got: {result:?}"
    );

    // With the type active again, the same insert proceeds.
    let mut connection = pool.get().await.expect("raw connection");
    sql_query("UPDATE product_types SET status = 'active' WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_type_id.value())
        .execute(&mut connection)
        .await
        .expect("product type restored to active");
    drop(connection);

    let retry = second_product(product_type_id, value);
    let retry_id = retry.id();
    product_repository
        .insert(retry)
        .await
        .expect("insert succeeds once the type is active again");

    product_repository
        .delete(retry_id)
        .await
        .expect("retry product deletes");

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn insert_waits_on_attribute_lock_and_rejects_archived_attribute() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let attribute = fixtures
        .create_text_attribute()
        .await
        .expect("active text attribute creates");
    let value = ProductAttributeValue::with_value(attribute.id(), "متن آزمایشی")
        .expect("text value builds");

    let existing = fixtures
        .create_product_with_values(vec![value.clone()])
        .await
        .expect("fixture product creates");
    let product_type_id = existing.product_type_id();

    let mut blocker = pool.get().await.expect("blocker connection");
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
        .expect("attribute archived in blocker transaction");

    let candidate = second_product(product_type_id, value);
    let insert_repository = product_repository.clone();
    let insert_handle = tokio::spawn(async move { insert_repository.insert(candidate).await });

    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !insert_handle.is_finished(),
        "product insert must wait on the attribute row lock"
    );

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    let result = insert_handle.await.expect("insert task completes");
    assert!(
        matches!(result, Err(ProductRepositoryError::AttributeNotActive)),
        "insert referencing an archived attribute must fail under the lock, got: {result:?}"
    );

    fixtures.cleanup().await.expect("cleanup");
}

// ---------------------------------------------------------------------------
// Authoritative `has_variants` returned by `ProductRepository::update`.
//
// The update transaction locks the product type row, then the product
// row, and only then reads variant existence on the same connection.
// Variant creation (type row, then product row) and deletion (product
// row first) serialize on those same locks, so no variant can appear
// or disappear between that read and the commit. The flag returned to
// the caller is therefore authoritative for ProductMode at the
// update's linearization point (its commit) — which is what mutation
// responses report even when post-commit variant enrichment fails.
//
// The tests below prove the interleavings with a raw blocker
// transaction holding the product row lock: the update is observed
// (via pg_stat_activity / pg_blocking_pids) waiting inside its
// transaction, a concurrent variant insert/delete is observed
// waiting behind it, and only then is the blocker released. No
// sleeps are used for synchronization (the two older tests above
// predate the polling helpers).
// ---------------------------------------------------------------------------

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

#[derive(diesel::QueryableByName)]
struct LockActivityTextRow {
    #[diesel(sql_type = diesel::sql_types::Text)]
    line: String,
}

#[derive(diesel::QueryableByName)]
struct DiagCountsRow {
    #[diesel(sql_type = diesel::sql_types::BigInt)]
    lock_waiters: i64,
    #[diesel(sql_type = diesel::sql_types::BigInt)]
    blocking: i64,
    #[diesel(sql_type = diesel::sql_types::BigInt)]
    by_relation: i64,
}

/// Temporary diagnostic: snapshot of lock-waiting sessions
/// (and the blocker's own session) for panic messages.
async fn lock_activity_snapshot(
    pool: &byjens_shop::shared::database::DbPool,
    blocker_pid: i32,
) -> String {
    let Ok(mut conn) = pool.get().await else {
        return "    (no connection)".to_owned();
    };
    let row = sql_query(
        "SELECT coalesce(string_agg(format('pid=%s wait=%s/%s state=%s blocking=%s query=%s', \
         pid, wait_event_type, wait_event, state, pg_blocking_pids(pid), left(query, 200)), E'\\n    '), \
         '(no lock-waiting sessions)') AS line \
         FROM pg_stat_activity \
         WHERE wait_event_type = 'Lock' OR pid = $1 OR query LIKE '%FOR UPDATE%'",
    )
    .bind::<sql_types::Integer, _>(blocker_pid)
    .get_result::<LockActivityTextRow>(&mut conn)
    .await;
    let counts = sql_query(
        "SELECT \
         (SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock') AS lock_waiters, \
         (SELECT count(*) FROM pg_stat_activity WHERE $1 = ANY (pg_blocking_pids(pid))) AS blocking, \
         (SELECT count(*) FROM pg_stat_activity WHERE query LIKE $2) AS by_relation",
    )
    .bind::<sql_types::Integer, _>(blocker_pid)
    .bind::<sql_types::Text, _>("%\"products\"%")
    .get_result::<DiagCountsRow>(&mut conn)
    .await;
    let counts_line = match counts {
        Ok(counts) => format!(
            "    helper predicates: lock_waiters={} blocking={} by_relation={}",
            counts.lock_waiters, counts.blocking, counts.by_relation
        ),
        Err(error) => format!("    helper predicates query failed: {error:?}"),
    };
    match row {
        Ok(row) => format!("    {}\n{counts_line}", row.line),
        Err(error) => format!("    (snapshot query failed: {error:?})\n{counts_line}"),
    }
}

/// Waits until at least `min_waiters` sessions are blocked on a lock
/// held by `blocker_pid` while running a query against `relation`.
/// Mirrors the helper in the product-type activation tests.
async fn wait_for_lock_waiters(
    pool: &byjens_shop::shared::database::DbPool,
    blocker_pid: i32,
    relation: &str,
    min_waiters: i64,
) -> bool {
    let pattern = format!("%\"{relation}\"%");
    // TEMPORARY DIAGNOSTIC: shortened from 10s so the failure
    // snapshot runs before either side's 10s timeout fires.
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    let mut polls = 0u32;
    let mut checkout_errors = 0u32;
    let mut last = String::new();

    loop {
        let mut conn = match pool.get().await {
            Ok(conn) => conn,
            Err(error) => {
                checkout_errors += 1;
                last = format!("checkout err={error:?}");
                if std::time::Instant::now() >= deadline {
                    eprintln!(
                        "wait_for_lock_waiters exhausted: polls={polls} checkout_errors={checkout_errors} last={last}"
                    );
                    return false;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
                continue;
            }
        };
        polls += 1;
        let waiting = sql_query(
            "SELECT count(*) AS count FROM pg_stat_activity \\
             WHERE wait_event_type = 'Lock' \\
               AND $1 = ANY (pg_blocking_pids(pid)) \\
               AND query LIKE $2",
        )
        .bind::<sql_types::Integer, _>(blocker_pid)
        .bind::<sql_types::Text, _>(&pattern)
        .get_result::<CountRow>(&mut conn)
        .await;

        last = match &waiting {
            Ok(row) => format!("count={}", row.count),
            Err(error) => format!("err={error:?}"),
        };
        if matches!(waiting, Ok(row) if row.count >= min_waiters) {
            return true;
        }

        if std::time::Instant::now() >= deadline {
            eprintln!(
                "wait_for_lock_waiters exhausted: polls={polls} checkout_errors={checkout_errors} last={last}"
            );
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Waits until some session is blocked on a lock while running a
/// query against `relation` (blocker unspecified — used when the
/// blocker is the concurrently-running update transaction whose
/// backend pid the test does not know).
async fn wait_for_relation_waiter(
    pool: &byjens_shop::shared::database::DbPool,
    relation: &str,
) -> bool {
    let pattern = format!("%\"{relation}\"%");
    let deadline = std::time::Instant::now() + Duration::from_secs(10);

    loop {
        let Ok(mut conn) = pool.get().await else {
            return false;
        };
        let waiting = sql_query(
            "SELECT count(*) AS count FROM pg_stat_activity \\
             WHERE wait_event_type = 'Lock' \\
               AND query LIKE $1",
        )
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

struct AxisSetup {
    axis_id: byjens_shop::shared::kernel::AttributeId,
    option_id: byjens_shop::shared::kernel::AttributeOptionId,
    product: Product,
}

async fn create_axis_product(
    fixtures: &mut ProductFixtures<'_>,
    product_repository: &PostgresProductRepository,
    product_type_repository: &PostgresProductTypeRepository,
) -> AxisSetup {
    let (attribute, option_id) = fixtures
        .create_select_attribute()
        .await
        .expect("active select attribute creates");
    let product_type_id = fixtures
        .create_active_product_type(&[])
        .await
        .expect("active product type creates");

    product_type_repository
        .attach_attribute(product_type_id, attribute.id(), false, true)
        .await
        .expect("axis attribute attaches");

    let unique_id = Uuid::new_v4().simple().to_string();
    let product = Product::create(
        ProductId::new(),
        format!("محصول آزمایشی {unique_id}"),
        format!("Test Product {unique_id}"),
        format!("test-product-{unique_id}"),
        None,
        product_type_id,
        Utc::now(),
    )
    .expect("product creates");

    product_repository
        .insert(product.clone())
        .await
        .expect("product inserts");

    // Reload so `updated_at` carries the stored precision, as the
    // repository update uses it for optimistic locking.
    let stored = product_repository
        .find_by_id(product.id())
        .await
        .expect("product reloads")
        .expect("product exists");

    AxisSetup {
        axis_id: attribute.id(),
        option_id,
        product: stored,
    }
}

fn first_variant(setup: &AxisSetup) -> ProductVariant {
    ProductVariant::create(
        ProductVariantId::new(),
        setup.product.id(),
        None,
        100,
        1,
        vec![VariantAttributeOption {
            attribute_id: setup.axis_id,
            option_id: setup.option_id,
        }],
        Utc::now(),
    )
    .expect("variant builds")
}

#[tokio::test]
async fn update_reports_no_variants_when_first_variant_creation_is_queued_behind_it() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let variant_repository = PostgresProductVariantRepository::new(pool.clone());
    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let setup =
        create_axis_product(&mut fixtures, &product_repository, &product_type_repository).await;
    let product_id = setup.product.id();

    let mut updated = setup.product.clone();
    updated
        .change_title_en("Updated concurrently")
        .expect("title changes");

    // Hold the product row lock, then queue the update behind it:
    // the update takes the product type lock first and waits on
    // the product row inside its transaction.
    let mut blocker = pool.get().await.expect("blocker connection");
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    let blocker_pid = sql_query("SELECT pg_backend_pid() AS pid")
        .get_result::<PidRow>(&mut blocker)
        .await
        .expect("blocker pid reads")
        .pid;
    sql_query("SELECT id FROM products WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(product_id.value())
        .execute(&mut blocker)
        .await
        .expect("product row locked by blocker");

    let update_repository = product_repository.clone();
    let update_handle = tokio::spawn(async move { update_repository.update(updated, &[]).await });

    let update_queued = wait_for_lock_waiters(&pool, blocker_pid, "products", 1).await;
    if !update_queued {
        let snapshot = lock_activity_snapshot(&pool, blocker_pid).await;
        sql_query("COMMIT").execute(&mut blocker).await.ok();
        let outcome = update_handle.await;
        panic!(
            "product update must queue on the product row lock inside its transaction\n    lock activity:\n{snapshot}\n    update outcome after release: {outcome:?}"
        );
    }

    // Queue the first variant creation behind the update: it
    // blocks on the product type lock the update already holds.
    let insert_repository = variant_repository.clone();
    let variant = first_variant(&setup);
    let insert_handle = tokio::spawn(async move { insert_repository.insert(variant).await });

    let insert_queued = wait_for_relation_waiter(&pool, "product_types").await;
    if !insert_queued {
        sql_query("COMMIT").execute(&mut blocker).await.ok();
        let _ = update_handle.await;
        let _ = insert_handle.await;
        panic!("variant insert must queue on the product type lock held by the update");
    }

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    // The update's serialization point precedes the insert: its
    // in-transaction existence read still observes no variants,
    // because the insert cannot commit until the update releases
    // the product type and product locks.
    let (updated_product, has_variants) = update_handle
        .await
        .expect("update task completes")
        .expect("concurrent update succeeds");
    assert_eq!(updated_product.title_en().as_str(), "Updated concurrently");
    assert!(
        !has_variants,
        "existence read under the product lock precedes the queued first insert"
    );

    insert_handle
        .await
        .expect("insert task completes")
        .expect("queued first variant insert succeeds afterwards");

    assert!(
        variant_repository
            .has_variants(product_id)
            .await
            .expect("variant existence reads"),
        "the queued insert committed after the update"
    );

    let mut connection = pool.get().await.expect("cleanup connection");
    sql_query("DELETE FROM products WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_id.value())
        .execute(&mut connection)
        .await
        .expect("fixture product deletes");
    drop(connection);

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn update_reports_variants_when_last_variant_deletion_is_queued_behind_it() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let variant_repository = PostgresProductVariantRepository::new(pool.clone());
    let product_type_repository = PostgresProductTypeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let setup =
        create_axis_product(&mut fixtures, &product_repository, &product_type_repository).await;
    let product_id = setup.product.id();

    let variant = first_variant(&setup);
    let variant_id = variant.id();
    variant_repository
        .insert(variant)
        .await
        .expect("fixture variant inserts");

    let mut updated = setup.product.clone();
    updated
        .change_title_en("Updated concurrently")
        .expect("title changes");

    let mut blocker = pool.get().await.expect("blocker connection");
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker begins");
    let blocker_pid = sql_query("SELECT pg_backend_pid() AS pid")
        .get_result::<PidRow>(&mut blocker)
        .await
        .expect("blocker pid reads")
        .pid;
    sql_query("SELECT id FROM products WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(product_id.value())
        .execute(&mut blocker)
        .await
        .expect("product row locked by blocker");

    // Queue the update first and observe it waiting before the
    // deletion is even started, so the update is ahead of the
    // deletion in the product row lock queue.
    let update_repository = product_repository.clone();
    let update_handle = tokio::spawn(async move { update_repository.update(updated, &[]).await });

    let update_queued = wait_for_lock_waiters(&pool, blocker_pid, "products", 1).await;
    if !update_queued {
        let snapshot = lock_activity_snapshot(&pool, blocker_pid).await;
        sql_query("COMMIT").execute(&mut blocker).await.ok();
        let outcome = update_handle.await;
        panic!(
            "product update must queue on the product row lock inside its transaction\n    lock activity:\n{snapshot}\n    update outcome after release: {outcome:?}"
        );
    }

    let delete_repository = variant_repository.clone();
    let delete_handle =
        tokio::spawn(async move { delete_repository.delete(product_id, variant_id).await });

    let both_queued = wait_for_lock_waiters(&pool, blocker_pid, "products", 2).await;
    if !both_queued {
        sql_query("COMMIT").execute(&mut blocker).await.ok();
        let _ = update_handle.await;
        let _ = delete_handle.await;
        panic!("variant deletion must queue on the product row lock behind the update");
    }

    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    // Granted the product lock first, the update's in-transaction
    // existence read still observes the variant: the deletion is
    // serialized strictly after this update's commit.
    let (updated_product, has_variants) = update_handle
        .await
        .expect("update task completes")
        .expect("concurrent update succeeds");
    assert_eq!(updated_product.title_en().as_str(), "Updated concurrently");
    assert!(
        has_variants,
        "existence read under the product lock precedes the queued last-variant deletion"
    );

    delete_handle
        .await
        .expect("delete task completes")
        .expect("queued last variant deletion succeeds afterwards");

    assert!(
        !variant_repository
            .has_variants(product_id)
            .await
            .expect("variant existence reads"),
        "the queued deletion committed after the update"
    );

    let mut connection = pool.get().await.expect("cleanup connection");
    sql_query("DELETE FROM products WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_id.value())
        .execute(&mut connection)
        .await
        .expect("fixture product deletes");
    drop(connection);

    fixtures.cleanup().await.expect("cleanup");
}
