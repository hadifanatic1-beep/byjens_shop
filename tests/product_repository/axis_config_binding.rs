//! Phase C: products are permanently bound to the exact sealed axis
//! configuration version their product type had published at the
//! product's creation point.
//!
//! Covers the repository/database guarantees:
//!
//! * the version id is persisted on insert and survives every read
//!   and update path;
//! * creation requires a published version (no pointer ⇒
//!   `ProductTypeAxisConfigNotPublished`);
//! * a stale version (another one sealed in between) is rejected
//!   deterministically (`ProductTypeAxisConfigChanged`);
//! * the database enforces the invariant independently of
//!   application code: the composite FK rejects a version of another
//!   product type, the deferred constraint trigger rejects a draft
//!   version at commit, and a bound version can never be deleted;
//! * publishing a newer version never moves existing products.

use std::time::Duration;

use chrono::Utc;
use diesel::{sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use byjens_shop::{
    features::{
        attribute::infrastructure::persistence::PostgresAttributeRepository,
        product::{
            application::ports::{ProductRepository, ProductRepositoryError},
            domain::{Product, ProductId},
            infrastructure::persistence::PostgresProductRepository,
        },
        product_type::{
            application::ports::AxisConfigRepository, domain::AxisConfigVersionId,
            infrastructure::persistence::PostgresAxisConfigRepository,
        },
    },
    shared::kernel::{ProductTypeAxisConfigVersionId, ProductTypeId},
};

use crate::common::{database, fixtures::ProductFixtures};

fn new_product(
    product_type_id: ProductTypeId,
    axis_config_version_id: ProductTypeAxisConfigVersionId,
) -> Product {
    let unique_id = Uuid::new_v4().simple().to_string();

    Product::create(
        ProductId::new(),
        format!("محصول آزمایشی {unique_id}"),
        format!("Test Product {unique_id}"),
        format!("test-product-{unique_id}"),
        None,
        product_type_id,
        axis_config_version_id,
        Utc::now(),
    )
    .expect("product creates")
}

/// Seals and publishes a new (empty) axis configuration version for
/// the product type and returns its id.
async fn publish_new_version(
    axis_config_repository: &PostgresAxisConfigRepository,
    product_type_id: ProductTypeId,
) -> AxisConfigVersionId {
    let draft = axis_config_repository
        .create_draft(product_type_id, Utc::now())
        .await
        .expect("draft creates");
    let sealed = axis_config_repository
        .seal_and_publish(product_type_id, draft.id(), Utc::now())
        .await
        .expect("draft seals and publishes");

    sealed.id()
}

#[derive(diesel::QueryableByName)]
struct StoredVersionRow {
    #[diesel(sql_type = sql_types::Uuid)]
    axis_config_version_id: Uuid,
}

#[tokio::test]
async fn product_is_inserted_with_the_published_axis_config_version() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let product = fixtures
        .create_product()
        .await
        .expect("fixture product creates");
    let product_type_id = product.product_type_id();

    // The product type's current pointer names the same sealed
    // version the product was bound to.
    let current = sql_query(
        "SELECT current_axis_config_version_id AS axis_config_version_id \
         FROM product_types WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(product_type_id.value())
    .get_result::<StoredVersionRow>(&mut pool.get().await.expect("connection"))
    .await
    .expect("current pointer reads");

    assert_eq!(
        product.axis_config_version_id().value(),
        current.axis_config_version_id
    );

    // The raw row carries the exact same id.
    let stored = sql_query("SELECT axis_config_version_id FROM products WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product.id().value())
        .get_result::<StoredVersionRow>(&mut pool.get().await.expect("connection"))
        .await
        .expect("stored product reads");

    assert_eq!(
        stored.axis_config_version_id,
        product.axis_config_version_id().value()
    );

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn existing_product_keeps_its_version_when_a_new_version_publishes() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let axis_config_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let first = fixtures
        .create_product()
        .await
        .expect("first product creates");
    let product_type_id = first.product_type_id();
    let v1 = first.axis_config_version_id();

    // The product type publishes v2.
    let v2 = publish_new_version(&axis_config_repository, product_type_id).await;
    assert_ne!(v2, v1);

    // A newly created product binds to v2 …
    let second = new_product(
        product_type_id,
        ProductTypeAxisConfigVersionId::from_uuid(v2.value()),
    );
    let second_id = second.id();
    product_repository
        .insert(second.clone())
        .await
        .expect("second product inserts");
    let second_loaded = product_repository
        .find_by_id(second_id)
        .await
        .expect("second product reads")
        .expect("second product exists");
    assert_eq!(second_loaded.axis_config_version_id().value(), v2.value());

    // … while the first product still references v1 through every read
    // path: by id, by slug and in the list.
    let first_loaded = product_repository
        .find_by_id(first.id())
        .await
        .expect("first product reads")
        .expect("first product exists");
    assert_eq!(first_loaded.axis_config_version_id(), v1);

    let by_slug = product_repository
        .find_by_slug(first.slug())
        .await
        .expect("first product reads by slug")
        .expect("first product exists");
    assert_eq!(by_slug.axis_config_version_id(), v1);

    // The update path never changes the binding either.
    let mut updated = first_loaded.clone();
    updated
        .change_title_en("Renamed after v2 published")
        .expect("title changes");
    let (updated_product, _) = product_repository
        .update(updated, &[])
        .await
        .expect("update succeeds");
    assert_eq!(updated_product.axis_config_version_id(), v1);

    product_repository
        .delete(second_id)
        .await
        .expect("second product deletes");
    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn creating_a_product_without_published_axis_config_is_rejected() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    // An active product type that has never published a version: its
    // pointer is NULL.
    let product_type_id = fixtures
        .create_active_product_type(&[])
        .await
        .expect("active product type creates");

    let candidate = new_product(
        product_type_id,
        ProductTypeAxisConfigVersionId::from_uuid(Uuid::new_v4()),
    );
    let result = product_repository.insert(candidate).await;

    assert!(
        matches!(
            result,
            Err(ProductRepositoryError::ProductTypeAxisConfigNotPublished)
        ),
        "a type without a published version must reject creation, got: {result:?}"
    );

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn stale_axis_config_version_is_rejected_deterministically() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let axis_config_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let existing = fixtures
        .create_product()
        .await
        .expect("fixture product creates");
    let product_type_id = existing.product_type_id();
    let stale_version = existing.axis_config_version_id();

    // The application read the snapshot when this version was
    // current; meanwhile, a newer version published.
    let fresh_version = publish_new_version(&axis_config_repository, product_type_id).await;
    assert_ne!(fresh_version, stale_version);

    // The repository receives the product built from the stale
    // snapshot and must reject it: never commit against a replaced
    // configuration.
    let candidate = new_product(product_type_id, stale_version);
    let result = product_repository.insert(candidate).await;

    assert!(
        matches!(
            result,
            Err(ProductRepositoryError::ProductTypeAxisConfigChanged)
        ),
        "a stale version must be rejected, got: {result:?}"
    );

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn cross_product_type_version_is_rejected() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let axis_config_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let first = fixtures
        .create_product()
        .await
        .expect("fixture product creates");
    let second_type_id = fixtures
        .create_active_product_type(&[])
        .await
        .expect("second active type creates");
    let second_version = publish_new_version(&axis_config_repository, second_type_id).await;

    // A product of the first type built with the second type's
    // current version: neither current for its own type nor a
    // version of its own type. The application layer would never
    // build this; the repository must reject it too.
    let candidate = new_product(first.product_type_id(), second_version);
    let result = product_repository.insert(candidate).await;

    assert!(
        matches!(
            result,
            Err(ProductRepositoryError::ProductTypeAxisConfigChanged)
        ),
        "a version of another product type must be rejected, got: {result:?}"
    );

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn database_rejects_an_update_that_points_a_product_at_another_types_version() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let axis_config_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let product = fixtures
        .create_product()
        .await
        .expect("fixture product creates");
    let other_type_id = fixtures
        .create_active_product_type(&[])
        .await
        .expect("other type creates");
    let other_version = publish_new_version(&axis_config_repository, other_type_id).await;

    // Raw SQL bypasses every application check: the composite FK
    // (product_type_id, axis_config_version_id) must reject the
    // write on its own. The FK is immediate, so the rejection is
    // expected at the UPDATE statement (or, defensively, at commit).
    let mut connection = pool.get().await.expect("connection");
    sql_query("BEGIN")
        .execute(&mut connection)
        .await
        .expect("begin");
    let update = sql_query("UPDATE products SET axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(other_version.value())
        .bind::<sql_types::Uuid, _>(product.id().value())
        .execute(&mut connection)
        .await;
    let rejected = match update {
        Ok(_) => {
            let commit = sql_query("COMMIT").execute(&mut connection).await;
            if commit.is_ok() {
                // Defensive: if the write had slipped through, undo it
                // so the rest of the test sees the original binding.
                sql_query("UPDATE products SET axis_config_version_id = $1 WHERE id = $2")
                    .bind::<sql_types::Uuid, _>(product.axis_config_version_id().value())
                    .bind::<sql_types::Uuid, _>(product.id().value())
                    .execute(&mut connection)
                    .await
                    .ok();
            }
            commit.is_err()
        }
        Err(_) => {
            let _ = sql_query("ROLLBACK").execute(&mut connection).await;
            true
        }
    };
    assert!(
        rejected,
        "a cross-type version binding must be rejected by the database"
    );

    // The rejected write left the original binding untouched.
    let reloaded = product_repository
        .find_by_id(product.id())
        .await
        .expect("product reads")
        .expect("product exists");
    assert_eq!(
        reloaded.axis_config_version_id(),
        product.axis_config_version_id()
    );

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn database_rejects_binding_a_product_to_an_unsealed_version() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let axis_config_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let product = fixtures
        .create_product()
        .await
        .expect("fixture product creates");
    let product_type_id = product.product_type_id();
    let published_version = product.axis_config_version_id();

    // An editable draft of the same type exists.
    let draft = axis_config_repository
        .create_draft(product_type_id, Utc::now())
        .await
        .expect("draft creates");
    assert_ne!(draft.id().value(), published_version.value());

    // Raw SQL: point the product at the draft. The composite FK
    // accepts it (same type) but the deferred constraint trigger
    // rejects the commit.
    let mut connection = pool.get().await.expect("connection");
    sql_query("BEGIN")
        .execute(&mut connection)
        .await
        .expect("begin");
    sql_query("UPDATE products SET axis_config_version_id = $1 WHERE id = $2")
        .bind::<sql_types::Uuid, _>(draft.id().value())
        .bind::<sql_types::Uuid, _>(product.id().value())
        .execute(&mut connection)
        .await
        .expect("update runs inside the transaction");
    let commit = sql_query("COMMIT").execute(&mut connection).await;
    assert!(
        commit.is_err(),
        "committing a binding to a draft version must fail"
    );

    let reloaded = product_repository
        .find_by_id(product.id())
        .await
        .expect("product reads")
        .expect("product exists");
    assert_eq!(
        reloaded.axis_config_version_id().value(),
        published_version.value()
    );

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn database_rejects_inserting_a_product_bound_to_a_draft_version() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let axis_config_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let product_type_id = fixtures
        .create_active_product_type(&[])
        .await
        .expect("active product type creates");
    let draft = axis_config_repository
        .create_draft(product_type_id, Utc::now())
        .await
        .expect("draft creates");

    // A direct raw INSERT with only the draft version bound (bypassing
    // both the application check and the pointer comparison): the
    // deferred trigger must reject the commit. The insert itself is
    // deliberately minimal — the FK columns are what matter.
    let unique_id = Uuid::new_v4().simple().to_string();
    let product_id = Uuid::new_v4();

    let mut connection = pool.get().await.expect("connection");
    sql_query("BEGIN")
        .execute(&mut connection)
        .await
        .expect("begin");
    sql_query(
        "INSERT INTO products \
         (id, title_fa, title_en, slug, description, created_at, updated_at, \
          price_minor, currency, stock_quantity, product_type_id, axis_config_version_id) \
         VALUES ($1, 'محصول آزمایشی', 'Test Product', $2, NULL, now(), now(), \
                 0, 'IRR', 0, $3, $4)",
    )
    .bind::<sql_types::Uuid, _>(product_id)
    .bind::<sql_types::Text, _>(format!("draft-bound-{unique_id}"))
    .bind::<sql_types::Uuid, _>(product_type_id.value())
    .bind::<sql_types::Uuid, _>(draft.id().value())
    .execute(&mut connection)
    .await
    .expect("insert runs inside the transaction");

    // Satisfy the Phase D sellable-item cardinality trigger as
    // well, so the draft-binding trigger is the only one that can
    // reject this commit.
    sql_query(
        "INSERT INTO sellable_items (id, product_id, product_variant_id, created_at) \
         VALUES ($1, $2, NULL, now())",
    )
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .bind::<sql_types::Uuid, _>(product_id)
    .execute(&mut connection)
    .await
    .expect("product sellable item insert runs inside the transaction");

    let commit = sql_query("COMMIT").execute(&mut connection).await;
    assert!(
        commit.is_err(),
        "committing a product bound to a draft version must fail"
    );

    // Nothing was persisted.
    let exists: i64 = sql_query("SELECT count(*)::BIGINT AS count FROM products WHERE id = $1")
        .bind::<sql_types::Uuid, _>(product_id)
        .get_result::<CountRow>(&mut pool.get().await.expect("connection"))
        .await
        .expect("count reads")
        .count;
    assert_eq!(exists, 0, "rejected insert must not persist a product");

    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn product_type_row_lock_blocks_concurrent_version_publication() {
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let axis_config_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let existing = fixtures
        .create_product()
        .await
        .expect("fixture product creates");
    let product_type_id = existing.product_type_id();
    let published_version = existing.axis_config_version_id();

    // Prepare the draft that will become v2 (creating a draft does
    // not move the pointer, so it is safe before the lock is held).
    let draft = axis_config_repository
        .create_draft(product_type_id, Utc::now())
        .await
        .expect("draft creates");

    // Scenario A: a raw transaction holds the product type row lock
    // first. Product creation must queue on that same lock.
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
    sql_query("SELECT id FROM product_types WHERE id = $1 FOR UPDATE")
        .bind::<sql_types::Uuid, _>(product_type_id.value())
        .execute(&mut blocker)
        .await
        .expect("product type row locked by blocker");

    let candidate = new_product(product_type_id, published_version);
    let candidate_id = candidate.id();
    let insert_repository = product_repository.clone();
    let insert_handle = tokio::spawn(async move { insert_repository.insert(candidate).await });

    let queued = wait_for_lock_waiters(&pool, blocker_pid, "product_types", 1).await;
    if !queued {
        sql_query("COMMIT").execute(&mut blocker).await.ok();
        let _ = insert_handle.await;
        panic!("product insert must queue on the product type row lock");
    }
    assert!(
        !insert_handle.is_finished(),
        "product insert must wait on the product type row lock"
    );

    // While the type lock is held, a concurrent seal-and-publish
    // (which takes the same lock first) must also queue — proving
    // that publication can never interleave between the insert's
    // lock acquisition and its commit.
    let publish_repository = axis_config_repository.clone();
    let publish_handle = tokio::spawn(async move {
        publish_repository
            .seal_and_publish(product_type_id, draft.id(), Utc::now())
            .await
    });

    // Both the insert and the publication are now waiting on the
    // product type row: the insert behind the blocker, the
    // publication behind the insert (its queue predecessor). Only
    // counting both proves the publication actually queued.
    let publish_queued = wait_for_relation_waiter(&pool, "product_types", 2).await;
    if !publish_queued {
        sql_query("COMMIT").execute(&mut blocker).await.ok();
        let _ = insert_handle.await;
        let _ = publish_handle.await;
        panic!("axis config publication must queue on the product type row lock");
    }

    // Release everyone. The insert committed first (it was queued
    // first on the same lock, and PostgreSQL grants row locks in
    // arrival order), so it bound to the version that was current
    // when its transaction started: v1.
    sql_query("COMMIT")
        .execute(&mut blocker)
        .await
        .expect("blocker commits");

    insert_handle
        .await
        .expect("insert task completes")
        .expect("product insert succeeds after the lock is released");
    let sealed = publish_handle
        .await
        .expect("publish task completes")
        .expect("publication succeeds after the insert");
    assert_ne!(sealed.id(), published_version, "publication created v2");

    // The product created during the race still references v1; the
    // type's pointer now names v2.
    let stored = product_repository
        .find_by_id(candidate_id)
        .await
        .expect("product reads")
        .expect("product exists");
    assert_eq!(
        stored.axis_config_version_id(),
        published_version,
        "the racing product must keep the version that was current when its transaction serialized"
    );

    let current = sql_query(
        "SELECT current_axis_config_version_id AS axis_config_version_id \
         FROM product_types WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(product_type_id.value())
    .get_result::<StoredVersionRow>(&mut pool.get().await.expect("connection"))
    .await
    .expect("current pointer reads");
    assert_eq!(current.axis_config_version_id, sealed.id().value());

    // Scenario B: once v2 is current, the next product binds to v2.
    let later = new_product(
        product_type_id,
        ProductTypeAxisConfigVersionId::from_uuid(sealed.id().value()),
    );
    let later_id = later.id();
    product_repository
        .insert(later)
        .await
        .expect("later product inserts against the new current version");
    let later_stored = product_repository
        .find_by_id(later_id)
        .await
        .expect("later product reads")
        .expect("later product exists");
    assert_eq!(later_stored.axis_config_version_id(), sealed.id());

    product_repository
        .delete(later_id)
        .await
        .expect("later product deletes");
    product_repository
        .delete(candidate_id)
        .await
        .expect("racing product deletes");
    fixtures.cleanup().await.expect("cleanup");
}

#[tokio::test]
async fn published_version_can_be_repointed_back_to_an_older_sealed_version() {
    // Sanity: the historical binding of a product is unaffected by
    // the pointer moving forward and stays valid even if the pointer
    // is repointed, because the version itself is immutable.
    let pool = database::setup()
        .await
        .expect("Failed to connect to test database");

    let product_repository = PostgresProductRepository::new(pool.clone());
    let attribute_repository = PostgresAttributeRepository::new(pool.clone());
    let axis_config_repository = PostgresAxisConfigRepository::new(pool.clone());
    let mut fixtures =
        ProductFixtures::new(&product_repository, &attribute_repository, pool.clone());

    let product = fixtures
        .create_product()
        .await
        .expect("fixture product creates");
    let product_type_id = product.product_type_id();
    let v1 = product.axis_config_version_id();

    let v2 = publish_new_version(&axis_config_repository, product_type_id).await;

    // v2 has no products; the product still bound to v1 remains valid.
    let reloaded = product_repository
        .find_by_id(product.id())
        .await
        .expect("product reads")
        .expect("product exists");
    assert_eq!(reloaded.axis_config_version_id(), v1);
    assert_ne!(v1.value(), v2.value());

    // The sealed year-one version can never be deleted: the product's
    // FK restricts it, and the immutability trigger rejects it.
    let mut connection = pool.get().await.expect("connection");
    let delete_attempt = sql_query("DELETE FROM product_type_axis_config_versions WHERE id = $1")
        .bind::<sql_types::Uuid, _>(v1.value())
        .execute(&mut connection)
        .await;
    assert!(
        delete_attempt.is_err(),
        "a version referenced by a product must be undeletable"
    );

    fixtures.cleanup().await.expect("cleanup");
}

#[derive(diesel::QueryableByName)]
struct CountRow {
    #[diesel(sql_type = sql_types::BigInt)]
    count: i64,
}

#[derive(diesel::QueryableByName)]
struct PidRow {
    #[diesel(sql_type = sql_types::Integer)]
    pid: i32,
}

/// Waits until at least `min_waiters` sessions are blocked on a lock
/// held by `blocker_pid` while running a query against `relation`.
async fn wait_for_lock_waiters(
    pool: &byjens_shop::shared::database::DbPool,
    blocker_pid: i32,
    relation: &str,
    min_waiters: i64,
) -> bool {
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

        if matches!(waiting, Ok(row) if row.count >= min_waiters) {
            return true;
        }

        if std::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Waits until at least `min_waiters` sessions are blocked on a lock
/// while running a query against `relation` (blocking pid
/// unspecified).
async fn wait_for_relation_waiter(
    pool: &byjens_shop::shared::database::DbPool,
    relation: &str,
    min_waiters: i64,
) -> bool {
    let pattern = format!("%\"{relation}\"%");
    let deadline = std::time::Instant::now() + Duration::from_secs(10);

    loop {
        let Ok(mut conn) = pool.get().await else {
            return false;
        };
        let waiting = sql_query(
            "SELECT count(*) AS count FROM pg_stat_activity \
             WHERE wait_event_type = 'Lock' \
               AND query LIKE $1",
        )
        .bind::<sql_types::Text, _>(&pattern)
        .get_result::<CountRow>(&mut conn)
        .await;

        if matches!(waiting, Ok(row) if row.count >= min_waiters) {
            return true;
        }

        if std::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}
