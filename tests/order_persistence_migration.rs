//! PostgreSQL constraints for Order persistence, using a disposable database.

use std::{env, error::Error, time::Duration};

use chrono::{Duration as ChronoDuration, Utc};
use diesel::connection::SimpleConnection;
use diesel::{Connection, PgConnection, prelude::*, sql_query, sql_types};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use uuid::Uuid;

use byjens_shop::{
    features::order::{
        OrderRepository, OrderReservationCompletion, OrderReservationRepository,
        OrderReservationRepositoryError, PostgresOrderRepository,
        PostgresOrderReservationRepository,
        domain::{
            BuyerId, BuyerSnapshot, CurrencyCode, Money, Order, OrderId, OrderItem, OrderItemId,
            OrderNumber, ProductId, ShippingAddressSnapshot,
        },
    },
    shared::database::create_pool,
};

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

fn database_url() -> Result<String, Box<dyn Error + Send + Sync>> {
    dotenvy::dotenv().ok();
    Ok(env::var("TEST_DATABASE_URL")?)
}

fn database_url_with_name(base_url: &str, database: &str) -> String {
    match base_url.rsplit_once('/') {
        Some((prefix, _)) => format!("{prefix}/{database}"),
        None => base_url.to_owned(),
    }
}

struct ScratchDatabase {
    name: String,
    url: String,
}

impl ScratchDatabase {
    fn create() -> Self {
        let base = database_url().expect("TEST_DATABASE_URL is configured");
        let maintenance_url = database_url_with_name(&base, "postgres");
        let name = format!("byjens_shop_order_{}", Uuid::new_v4().simple());
        let mut maintenance =
            PgConnection::establish(&maintenance_url).expect("maintenance connection opens");
        sql_query(format!("CREATE DATABASE \"{name}\""))
            .execute(&mut maintenance)
            .expect("scratch database is created");

        let url = database_url_with_name(&base, &name);
        let mut connection = PgConnection::establish(&url).expect("scratch connection opens");
        connection
            .run_pending_migrations(MIGRATIONS)
            .expect("all migrations apply");

        Self { name, url }
    }

    fn connect(&self) -> PgConnection {
        PgConnection::establish(&self.url).expect("scratch connection opens")
    }
}

impl Drop for ScratchDatabase {
    fn drop(&mut self) {
        let Ok(base) = database_url() else { return };
        let maintenance_url = database_url_with_name(&base, "postgres");
        let Ok(mut maintenance) = PgConnection::establish(&maintenance_url) else {
            return;
        };
        let _ = sql_query(format!(
            "DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)",
            self.name
        ))
        .execute(&mut maintenance);
    }
}

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = sql_types::BigInt)]
    count: i64,
}

fn count(conn: &mut PgConnection, sql: &str, order_id: Uuid) -> i64 {
    sql_query(sql)
        .bind::<sql_types::Uuid, _>(order_id)
        .get_result::<CountRow>(conn)
        .expect("count query succeeds")
        .count
}

fn new_test_order() -> Order {
    let now = Utc::now();
    let currency = CurrencyCode::new("USD").expect("currency is valid");
    let item = OrderItem::new(
        OrderItemId::new(),
        ProductId::new(),
        None,
        Some("SKU-ORDER-1".to_owned()),
        "Order repository test item",
        2,
        Money::new(1_250, currency.clone()).expect("unit price is valid"),
    )
    .expect("order item is valid");

    Order::create(
        OrderId::new(),
        OrderNumber::new(Uuid::new_v4().simple().to_string().to_ascii_uppercase())
            .expect("order number is valid"),
        BuyerId::from_uuid(Uuid::new_v4()),
        BuyerSnapshot::new("Ada", "Lovelace", "+12025550100", None)
            .expect("buyer snapshot is valid"),
        ShippingAddressSnapshot::new(
            "Grace Hopper",
            "+12025550101",
            "US",
            Some("Virginia".to_owned()),
            "Ashburn",
            Some("20147".to_owned()),
            "123 Main Street",
            None,
            Some(39.0438),
            Some(-77.4874),
        )
        .expect("shipping snapshot is valid"),
        vec![item],
        currency,
        Some(now + ChronoDuration::minutes(15)),
        now,
    )
    .expect("order is valid")
}

#[test]
fn order_snapshots_are_persisted_and_order_items_cascade_with_the_order() {
    let db = ScratchDatabase::create();
    let mut conn = db.connect();
    let order_id = Uuid::new_v4();
    let user_id = Uuid::new_v4();
    let product_id = Uuid::new_v4();
    let item_id = Uuid::new_v4();

    // The user ID is an opaque Authentication/User reference. Buyer and
    // recipient details intentionally differ for gift/shipping scenarios.
    sql_query(
        "INSERT INTO orders (
            id, number, buyer_user_id, status,
            buyer_first_name, buyer_last_name, buyer_phone, buyer_email,
            recipient_name, recipient_phone, shipping_country, shipping_region,
            shipping_city, shipping_postal_code, shipping_address_line_1,
            shipping_address_line_2, shipping_latitude_e7, shipping_longitude_e7,
            currency, subtotal_minor, total_minor, total_quantity,
            reservation_expires_at, created_at, updated_at
        ) VALUES (
            $1, 'ORD-TEST-0001', $2, 'pending_payment',
            'Ada', 'Lovelace', '+12025550100', 'ada@example.com',
            'Grace Hopper', '+12025550101', 'US', 'Virginia',
            'Ashburn', '20147', '123 Main Street',
            NULL, 390438000, -774874000,
            'USD', 2500, 2500, 2, NULL, now(), now()
        )",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .bind::<sql_types::Uuid, _>(user_id)
    .execute(&mut conn)
    .expect("order snapshot insert succeeds");

    sql_query(
        "INSERT INTO order_items (
            id, order_id, product_id, variant_id, sku_snapshot, title_snapshot,
            quantity, fulfilled_quantity, unit_price_minor, line_total_minor
        ) VALUES ($1, $2, $3, NULL, 'SKU-1', 'Widget snapshot', 2, 0, 1250, 2500)",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(order_id)
    .bind::<sql_types::Uuid, _>(product_id)
    .execute(&mut conn)
    .expect("order item insert succeeds");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_items WHERE order_id = $1",
            order_id
        ),
        1
    );

    sql_query("DELETE FROM orders WHERE id = $1")
        .bind::<sql_types::Uuid, _>(order_id)
        .execute(&mut conn)
        .expect("order deletes");

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_items WHERE order_id = $1",
            order_id
        ),
        0,
        "order item rows are owned by and cascade with their order"
    );
}

#[tokio::test]
async fn insert_with_reservation_persists_order_and_intents_atomically() {
    let db = ScratchDatabase::create();
    let pool = create_pool(&db.url).expect("database pool is created");
    let repository = PostgresOrderRepository::new(pool);
    let order = new_test_order();
    let order_id = order.id().value();

    repository
        .insert_with_reservation(order, "MAIN")
        .await
        .expect("order and reservation intents commit together");

    let mut conn = db.connect();
    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM orders WHERE id = $1",
            order_id
        ),
        1
    );
    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_items WHERE order_id = $1",
            order_id
        ),
        1
    );
    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_reservation_attempts WHERE order_id = $1",
            order_id
        ),
        1
    );
    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_item_reservations WHERE order_id = $1",
            order_id
        ),
        1
    );

    let invalid_order = new_test_order();
    let invalid_order_id = invalid_order.id().value();
    assert!(
        repository
            .insert_with_reservation(invalid_order, "bad warehouse code")
            .await
            .is_err(),
        "invalid warehouse data must reject the transaction"
    );

    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM orders WHERE id = $1",
            invalid_order_id
        ),
        0,
        "failed reservation initialization must roll back the order row"
    );
    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_items WHERE order_id = $1",
            invalid_order_id
        ),
        0,
        "failed reservation initialization must roll back order items"
    );
    assert_eq!(
        count(
            &mut conn,
            "SELECT count(*) AS count FROM order_reservation_attempts WHERE order_id = $1",
            invalid_order_id
        ),
        0,
        "failed reservation initialization must not leave a worker-visible attempt"
    );
}

#[derive(QueryableByName)]
struct ClaimedAttemptRow {
    #[diesel(sql_type = sql_types::Uuid)]
    order_id: Uuid,
    #[diesel(sql_type = sql_types::Uuid)]
    claim_token: Uuid,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Timestamptz>)]
    claimed_until: Option<chrono::DateTime<chrono::Utc>>,
    #[diesel(sql_type = sql_types::Varchar)]
    status: String,
    #[diesel(sql_type = sql_types::Integer)]
    attempt_count: i32,
}

const CLAIM_NEXT_RESERVATION_ATTEMPT: &str = r#"
    WITH candidate AS (
        SELECT order_id
        FROM order_reservation_attempts
        WHERE status IN ('pending', 'reserving', 'compensating')
          AND next_attempt_at <= NOW()
          AND (claimed_until IS NULL OR claimed_until <= NOW())
        ORDER BY next_attempt_at, created_at, order_id
        FOR UPDATE SKIP LOCKED
        LIMIT 1
    )
    UPDATE order_reservation_attempts AS attempt
    SET claim_token = $1,
        claimed_until = NOW() + make_interval(secs => $2::double precision),
        attempt_count = attempt.attempt_count + 1,
        status = CASE
            WHEN attempt.status = 'pending' THEN 'reserving'
            ELSE attempt.status
        END,
        updated_at = NOW()
    FROM candidate
    WHERE attempt.order_id = candidate.order_id
    RETURNING
        attempt.order_id,
        attempt.claim_token,
        attempt.claimed_until,
        attempt.status,
        attempt.attempt_count
"#;

fn insert_order_with_reservation_attempt(conn: &mut PgConnection, order_id: Uuid) {
    sql_query(
        "INSERT INTO orders (
            id, number, buyer_user_id, status,
            buyer_first_name, buyer_last_name, buyer_phone, buyer_email,
            recipient_name, recipient_phone, shipping_country, shipping_region,
            shipping_city, shipping_postal_code, shipping_address_line_1,
            shipping_address_line_2, shipping_latitude_e7, shipping_longitude_e7,
            currency, subtotal_minor, total_minor, total_quantity,
            reservation_expires_at, created_at, updated_at
        ) VALUES (
            $1, 'ORD-CLAIM-0001', $2, 'pending_payment',
            'Ada', 'Lovelace', '+12025550100', NULL,
            'Ada Lovelace', '+12025550100', 'US', NULL,
            'Ashburn', NULL, '123 Main Street',
            NULL, NULL, NULL,
            'USD', 1000, 1000, 1, NOW() + INTERVAL '15 minutes', NOW(), NOW()
        )",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(conn)
    .expect("order insert succeeds");

    sql_query(
        "INSERT INTO order_reservation_attempts (
            order_id, warehouse_code, reservation_expires_at
        ) VALUES ($1, 'MAIN', NOW() + INTERVAL '15 minutes')",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .execute(conn)
    .expect("reservation attempt insert succeeds");
}

#[test]
fn reservation_attempt_claim_is_exclusive_and_recoverable_after_lease_expiry() {
    let db = ScratchDatabase::create();
    let order_id = Uuid::new_v4();
    let first_token = Uuid::new_v4();
    let second_token = Uuid::new_v4();

    let mut first_conn = db.connect();
    insert_order_with_reservation_attempt(&mut first_conn, order_id);

    // Keep the first claim transaction open: a second worker must skip the
    // locked row rather than wait for it or claim the same attempt.
    first_conn
        .batch_execute("BEGIN")
        .expect("transaction begins");
    let first_claim = sql_query(CLAIM_NEXT_RESERVATION_ATTEMPT)
        .bind::<sql_types::Uuid, _>(first_token)
        .bind::<sql_types::BigInt, _>(60_i64)
        .get_result::<ClaimedAttemptRow>(&mut first_conn)
        .expect("first worker claims the attempt");

    assert_eq!(first_claim.order_id, order_id);
    assert_eq!(first_claim.claim_token, first_token);
    assert_eq!(first_claim.status, "reserving");
    assert!(first_claim.claimed_until.is_some());
    assert_eq!(first_claim.attempt_count, 1);

    let mut second_conn = db.connect();
    let competing_claim = sql_query(CLAIM_NEXT_RESERVATION_ATTEMPT)
        .bind::<sql_types::Uuid, _>(second_token)
        .bind::<sql_types::BigInt, _>(60_i64)
        .get_result::<ClaimedAttemptRow>(&mut second_conn)
        .optional()
        .expect("competing claim query succeeds");
    assert!(
        competing_claim.is_none(),
        "a concurrent worker must not claim a row locked by another worker"
    );

    first_conn
        .batch_execute("ROLLBACK")
        .expect("first transaction rolls back");

    let recovered_claim = sql_query(CLAIM_NEXT_RESERVATION_ATTEMPT)
        .bind::<sql_types::Uuid, _>(second_token)
        .bind::<sql_types::BigInt, _>(60_i64)
        .get_result::<ClaimedAttemptRow>(&mut second_conn)
        .expect("second worker claims after rollback");

    assert_eq!(recovered_claim.claim_token, second_token);
    assert_eq!(recovered_claim.attempt_count, 1);

    // Simulate a worker crash: expire its lease, then ensure a new worker can
    // reclaim the same durable attempt with a new fencing token.
    sql_query(
        "UPDATE order_reservation_attempts
         SET claimed_until = NOW() - INTERVAL '1 second'
         WHERE order_id = $1",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .execute(&mut second_conn)
    .expect("lease expires");

    let recovery_token = Uuid::new_v4();
    let reclaimed = sql_query(CLAIM_NEXT_RESERVATION_ATTEMPT)
        .bind::<sql_types::Uuid, _>(recovery_token)
        .bind::<sql_types::BigInt, _>(60_i64)
        .get_result::<ClaimedAttemptRow>(&mut second_conn)
        .expect("expired lease is reclaimed");

    assert_eq!(reclaimed.claim_token, recovery_token);
    assert_eq!(reclaimed.attempt_count, 2);
    assert_eq!(reclaimed.status, "reserving");
}

fn insert_order_with_item(conn: &mut PgConnection, order_id: Uuid, item_id: Uuid) {
    sql_query(
        "INSERT INTO orders (
            id, number, buyer_user_id, status,
            buyer_first_name, buyer_last_name, buyer_phone, buyer_email,
            recipient_name, recipient_phone, shipping_country, shipping_region,
            shipping_city, shipping_postal_code, shipping_address_line_1,
            shipping_address_line_2, shipping_latitude_e7, shipping_longitude_e7,
            currency, subtotal_minor, total_minor, total_quantity,
            reservation_expires_at, created_at, updated_at
        ) VALUES (
            $1, 'ORD-REPO-0001', $2, 'pending_payment',
            'Ada', 'Lovelace', '+12025550100', NULL,
            'Ada Lovelace', '+12025550100', 'US', NULL,
            'Ashburn', NULL, '123 Main Street',
            NULL, NULL, NULL,
            'USD', 1000, 1000, 2, NOW() + INTERVAL '15 minutes', NOW(), NOW()
        )",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(conn)
    .expect("order insert succeeds");

    sql_query(
        "INSERT INTO order_items (
            id, order_id, product_id, variant_id, sku_snapshot, title_snapshot,
            quantity, fulfilled_quantity, unit_price_minor, line_total_minor
        ) VALUES ($1, $2, $3, NULL, 'SKU-REPO-1', 'Repository test item', 2, 0, 500, 1000)",
    )
    .bind::<sql_types::Uuid, _>(item_id)
    .bind::<sql_types::Uuid, _>(order_id)
    .bind::<sql_types::Uuid, _>(Uuid::new_v4())
    .execute(conn)
    .expect("order item insert succeeds");
}

#[tokio::test]
async fn order_repository_expires_only_due_pending_payment_orders() {
    let db = ScratchDatabase::create();
    let order_id = Uuid::new_v4();
    let item_id = Uuid::new_v4();

    let mut conn = db.connect();
    insert_order_with_item(&mut conn, order_id, item_id);
    drop(conn);

    let pool = create_pool(&db.url).expect("database pool is created");
    let reservation_repository = PostgresOrderReservationRepository::new(pool.clone());
    reservation_repository
        .initialize(order_id, "MAIN")
        .await
        .expect("reservation workflow initializes");
    let claim = reservation_repository
        .claim_next(Duration::from_secs(30))
        .await
        .expect("reservation claim succeeds")
        .expect("attempt is claimable");
    reservation_repository
        .record_reserved(
            order_id,
            claim.claim_token,
            item_id,
            Uuid::new_v4(),
            Uuid::new_v4(),
        )
        .await
        .expect("reserved inventory reference is persisted");
    reservation_repository
        .complete(
            order_id,
            claim.claim_token,
            OrderReservationCompletion::Reserved,
        )
        .await
        .expect("reservation attempt completes");

    let mut conn = db.connect();
    sql_query(
        "UPDATE orders
         SET created_at = NOW() - INTERVAL '5 minutes',
             updated_at = NOW() - INTERVAL '5 minutes',
             reservation_expires_at = NOW() - INTERVAL '1 second'
         WHERE id = $1",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .execute(&mut conn)
    .expect("order is made due for expiry");
    sql_query(
        "UPDATE order_reservation_attempts
         SET reservation_expires_at = NOW() - INTERVAL '1 second'
         WHERE order_id = $1",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .execute(&mut conn)
    .expect("reservation attempt expiry is aligned with the order");
    drop(conn);

    let repository = PostgresOrderRepository::new(pool);
    let expired = repository
        .expire_due_orders(Utc::now(), 10)
        .await
        .expect("due pending orders expire");

    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].value(), order_id);

    let mut conn = db.connect();
    #[derive(QueryableByName)]
    struct StatusRow {
        #[diesel(sql_type = sql_types::Varchar)]
        status: String,
    }
    let status = sql_query("SELECT status FROM orders WHERE id = $1")
        .bind::<sql_types::Uuid, _>(order_id)
        .get_result::<StatusRow>(&mut conn)
        .expect("order status query succeeds");
    assert_eq!(status.status, "expired");

    let attempt_status =
        sql_query("SELECT status FROM order_reservation_attempts WHERE order_id = $1")
            .bind::<sql_types::Uuid, _>(order_id)
            .get_result::<StatusRow>(&mut conn)
            .expect("attempt status query succeeds");
    assert_eq!(attempt_status.status, "failed");

    let line_status = sql_query("SELECT status FROM order_item_reservations WHERE order_id = $1")
        .bind::<sql_types::Uuid, _>(order_id)
        .get_result::<StatusRow>(&mut conn)
        .expect("reservation line status query succeeds");
    assert_eq!(line_status.status, "released");

    assert!(
        repository
            .expire_due_orders(Utc::now(), 10)
            .await
            .expect("repeated expiry is safe")
            .is_empty()
    );
}
#[tokio::test]
async fn reservation_repository_keeps_idempotency_keys_stable_and_persists_compensation() {
    let db = ScratchDatabase::create();
    let order_id = Uuid::new_v4();
    let item_id = Uuid::new_v4();

    let mut conn = db.connect();
    insert_order_with_item(&mut conn, order_id, item_id);
    drop(conn);

    let pool = create_pool(&db.url).expect("database pool is created");
    let repository = PostgresOrderReservationRepository::new(pool.clone());

    repository
        .initialize(order_id, "MAIN")
        .await
        .expect("reservation workflow initializes");
    let first_claim = repository
        .claim_next(Duration::from_secs(30))
        .await
        .expect("claim query succeeds")
        .expect("initialized attempt is claimable");

    assert_eq!(first_claim.order_id, order_id);
    assert_eq!(first_claim.lines.len(), 1);
    let renewed_until = repository
        .renew_claim(order_id, first_claim.claim_token, Duration::from_secs(45))
        .await
        .expect("active worker can renew its lease");
    assert!(renewed_until > first_claim.claimed_until);

    let stable_reserve_key = first_claim.lines[0].idempotency_key;
    let stable_release_key = first_claim.lines[0].release_idempotency_key;

    repository
        .initialize(order_id, "MAIN")
        .await
        .expect("initialization is idempotent");
    repository
        .release_claim(
            order_id,
            first_claim.claim_token,
            "simulated transient failure",
        )
        .await
        .expect("worker can release its claim");

    assert!(
        repository
            .claim_next(Duration::from_secs(30))
            .await
            .expect("backoff claim query succeeds")
            .is_none(),
        "a transiently failed attempt must respect its retry backoff"
    );

    let mut conn = db.connect();
    sql_query(
        "UPDATE order_reservation_attempts
         SET next_attempt_at = NOW() - INTERVAL '1 second'
         WHERE order_id = $1",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .execute(&mut conn)
    .expect("retry deadline is made due for the next assertion");

    let retry_claim = repository
        .claim_next(Duration::from_secs(30))
        .await
        .expect("retry claim query succeeds")
        .expect("released attempt becomes claimable after its backoff");

    assert_eq!(retry_claim.lines[0].idempotency_key, stable_reserve_key);
    assert_eq!(
        retry_claim.lines[0].release_idempotency_key,
        stable_release_key
    );

    let inventory_item_id = Uuid::new_v4();
    let reservation_id = Uuid::new_v4();
    repository
        .record_reserved(
            order_id,
            retry_claim.claim_token,
            item_id,
            inventory_item_id,
            reservation_id,
        )
        .await
        .expect("successful reserve result is persisted");
    repository
        .begin_compensation(order_id, retry_claim.claim_token)
        .await
        .expect("attempt enters compensation");
    repository
        .mark_release_pending(order_id, retry_claim.claim_token, item_id)
        .await
        .expect("release intent is persisted before the gateway call");
    repository
        .record_released(order_id, retry_claim.claim_token, item_id)
        .await
        .expect("successful release result is persisted");
    repository
        .complete(
            order_id,
            retry_claim.claim_token,
            OrderReservationCompletion::Compensated,
        )
        .await
        .expect("fully compensated attempt reaches its terminal state");

    #[derive(QueryableByName)]
    struct OrderStatusRow {
        #[diesel(sql_type = sql_types::Varchar)]
        status: String,
    }
    let order_status = sql_query("SELECT status FROM orders WHERE id = $1")
        .bind::<sql_types::Uuid, _>(order_id)
        .get_result::<OrderStatusRow>(&mut conn)
        .expect("order status query succeeds");
    assert_eq!(order_status.status, "cancelled");

    assert!(
        repository
            .claim_next(Duration::from_secs(30))
            .await
            .expect("terminal attempts are excluded from recovery")
            .is_none()
    );
}

#[tokio::test]
async fn reservation_repository_rejects_reinitialization_with_a_different_warehouse() {
    let db = ScratchDatabase::create();
    let order_id = Uuid::new_v4();
    let item_id = Uuid::new_v4();

    let mut conn = db.connect();
    insert_order_with_item(&mut conn, order_id, item_id);
    drop(conn);

    let pool = create_pool(&db.url).expect("database pool is created");
    let repository = PostgresOrderReservationRepository::new(pool);

    repository
        .initialize(order_id, "MAIN")
        .await
        .expect("first initialization succeeds");
    let error = repository
        .initialize(order_id, "SECONDARY")
        .await
        .expect_err("warehouse cannot change after attempt initialization");

    assert!(matches!(
        error,
        byjens_shop::features::order::OrderReservationRepositoryError::Conflict
    ));
}

#[tokio::test]
async fn expired_worker_cannot_release_its_own_stale_claim() {
    let db = ScratchDatabase::create();
    let order_id = Uuid::new_v4();
    let item_id = Uuid::new_v4();

    let mut conn = db.connect();
    insert_order_with_item(&mut conn, order_id, item_id);
    drop(conn);

    let pool = create_pool(&db.url).expect("database pool is created");
    let repository = PostgresOrderReservationRepository::new(pool.clone());
    repository
        .initialize(order_id, "MAIN")
        .await
        .expect("reservation workflow initializes");

    let stale_claim = repository
        .claim_next(Duration::from_secs(30))
        .await
        .expect("claim query succeeds")
        .expect("attempt is claimable");

    let mut conn = db.connect();
    sql_query(
        "UPDATE order_reservation_attempts
         SET claimed_until = NOW() - INTERVAL '1 second'
         WHERE order_id = $1",
    )
    .bind::<sql_types::Uuid, _>(order_id)
    .execute(&mut conn)
    .expect("lease is expired");

    let error = repository
        .release_claim(
            order_id,
            stale_claim.claim_token,
            "late worker attempted to release an expired claim",
        )
        .await
        .expect_err("an expired lease cannot be mutated by its former owner");

    assert!(matches!(error, OrderReservationRepositoryError::LeaseLost));

    let recovered = repository
        .claim_next(Duration::from_secs(30))
        .await
        .expect("recovery claim succeeds")
        .expect("expired attempt remains recoverable");

    assert_ne!(recovered.claim_token, stale_claim.claim_token);
}
