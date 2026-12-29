//! Deterministic proofs for the pooled-connection timeout
//! policy (F-09): PostgreSQL session timeouts are applied to
//! every pooled connection, a runaway statement or lock wait
//! is cancelled by the server (not just abandoned client-side),
//! pool exhaustion fails fast instead of hanging, and a
//! checkout whose future is cancelled mid-transaction never
//! leaks its transaction or locks into the pool.
//!
//! Synchronization is condition-based throughout: advisory
//! transaction locks (no fixture rows needed), `pg_backend_pid`
//! handshakes, and bounded polling of `pg_stat_activity` /
//! `pg_blocking_pids` (same idiom as the product-type
//! activation proofs). Sleeps appear only as poll intervals
//! and as the pg_sleep workload being timed out — never as
//! synchronization.

use std::time::{Duration, Instant};

use diesel::{result::DatabaseErrorInformation as _, sql_query, sql_types};
use diesel_async::{AsyncPgConnection, RunQueryDsl};

use byjens_shop::shared::database::{
    DbPool, DbPoolSettings, create_pool_with_max_size, create_pool_with_settings,
};

use crate::common::database;

type PooledConnection = diesel_async::pooled_connection::deadpool::Object<AsyncPgConnection>;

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
struct SettingRow {
    #[diesel(sql_type = diesel::sql_types::Text)]
    value: String,
}

fn disabled_settings() -> DbPoolSettings {
    DbPoolSettings {
        statement_timeout: None,
        lock_timeout: None,
        idle_in_transaction_timeout: None,
        pool_wait_timeout: None,
        pool_create_timeout: None,
        pool_recycle_timeout: None,
    }
}

async fn current_setting(
    conn: &mut PooledConnection,
    name: &str,
) -> Result<String, diesel::result::Error> {
    let row: SettingRow = sql_query(format!("SELECT current_setting('{name}') AS value"))
        .get_result(conn)
        .await?;
    Ok(row.value)
}

fn database_error_message(error: &diesel::result::Error) -> String {
    match error {
        diesel::result::Error::DatabaseError(_, info) => info.message().to_owned(),
        other => format!("{other:?}"),
    }
}

/// Waits until PostgreSQL reports a session blocked on a lock
/// held by `blocker_pid` while running a query matching
/// `pattern` (same proof shape as the activation tests).
async fn wait_for_lock_waiter(pool: &DbPool, blocker_pid: i32, pattern: &str) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);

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
        .bind::<sql_types::Text, _>(pattern)
        .get_result::<CountRow>(&mut conn)
        .await;

        if matches!(waiting, Ok(row) if row.count > 0) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

async fn wait_for_idle_in_transaction(pool: &DbPool, pid: i32) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);

    loop {
        let Ok(mut conn) = pool.get().await else {
            return false;
        };
        let waiting = sql_query(
            "SELECT count(*) AS count FROM pg_stat_activity \
             WHERE pid = $1 AND state = 'idle in transaction'",
        )
        .bind::<sql_types::Integer, _>(pid)
        .get_result::<CountRow>(&mut conn)
        .await;

        if matches!(waiting, Ok(row) if row.count > 0) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

async fn wait_for_backend_exit(pool: &DbPool, pid: i32) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);

    loop {
        let Ok(mut conn) = pool.get().await else {
            return false;
        };
        let remaining = sql_query("SELECT count(*) AS count FROM pg_stat_activity WHERE pid = $1")
            .bind::<sql_types::Integer, _>(pid)
            .get_result::<CountRow>(&mut conn)
            .await;

        if matches!(remaining, Ok(row) if row.count == 0) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Retries acquiring an advisory transaction lock on the pool
/// until it succeeds or the deadline passes. Each attempt runs
/// with a short `lock_timeout`, so a still-leaked lock fails
/// fast and the loop re-checks the outcome — the success of an
/// attempt is the proof that no abandoned transaction (and
/// its locks) survived on the pooled connection.
async fn acquire_advisory_lock_with_retries(pool: &DbPool, key: i64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);

    loop {
        if let Ok(mut conn) = pool.get().await {
            let attempt = async {
                sql_query("BEGIN").execute(&mut conn).await?;
                sql_query("SET LOCAL lock_timeout = '100ms'")
                    .execute(&mut conn)
                    .await?;
                sql_query(format!("SELECT pg_advisory_xact_lock({key})"))
                    .execute(&mut conn)
                    .await?;
                sql_query("COMMIT").execute(&mut conn).await
            }
            .await;

            if attempt.is_ok() {
                return true;
            }
            let _ = sql_query("ROLLBACK").execute(&mut conn).await;
        }

        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn pooled_connections_carry_the_configured_session_timeouts() {
    let control_pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let database_url = database::test_database_url().expect("TEST_DATABASE_URL is set");

    let settings = DbPoolSettings {
        statement_timeout: Some(Duration::from_secs(7)),
        lock_timeout: Some(Duration::from_secs(3)),
        idle_in_transaction_timeout: Some(Duration::from_secs(9)),
        pool_wait_timeout: None,
        pool_create_timeout: None,
        pool_recycle_timeout: None,
    };
    let pool = create_pool_with_settings(&database_url, 2, &settings).expect("pool builds");

    // Every checkout (fresh or recycled) carries the session
    // settings applied by the pool's post-create hook.
    for _ in 0..2 {
        let mut conn = pool.get().await.expect("checkout");
        assert_eq!(
            current_setting(&mut conn, "statement_timeout")
                .await
                .expect("statement_timeout setting"),
            "7s"
        );
        assert_eq!(
            current_setting(&mut conn, "lock_timeout")
                .await
                .expect("lock_timeout setting"),
            "3s"
        );
        assert_eq!(
            current_setting(&mut conn, "idle_in_transaction_session_timeout")
                .await
                .expect("idle_in_transaction_session_timeout setting"),
            "9s"
        );
    }

    // The default pool carries the documented defaults.
    let mut conn = control_pool.get().await.expect("control checkout");
    assert_eq!(
        current_setting(&mut conn, "statement_timeout")
            .await
            .expect("statement_timeout setting"),
        "25s"
    );
    assert_eq!(
        current_setting(&mut conn, "lock_timeout")
            .await
            .expect("lock_timeout setting"),
        "10s"
    );
    assert_eq!(
        current_setting(&mut conn, "idle_in_transaction_session_timeout")
            .await
            .expect("idle_in_transaction_session_timeout setting"),
        "10s"
    );
}

#[tokio::test]
async fn statement_timeout_cancels_a_long_statement_and_keeps_the_connection_usable() {
    let _control_pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let database_url = database::test_database_url().expect("TEST_DATABASE_URL is set");

    let settings = DbPoolSettings {
        statement_timeout: Some(Duration::from_millis(100)),
        ..disabled_settings()
    };
    let pool = create_pool_with_settings(&database_url, 1, &settings).expect("pool builds");
    let mut conn = pool.get().await.expect("checkout");

    let started = Instant::now();
    let result = sql_query("SELECT pg_sleep(2)").execute(&mut conn).await;
    let elapsed = started.elapsed();

    let error = result.expect_err("statement_timeout must cancel pg_sleep");
    let message = database_error_message(&error);
    assert!(
        message.contains("canceling statement due to statement timeout"),
        "unexpected error ({elapsed:?}): {message}"
    );
    assert!(
        elapsed < Duration::from_millis(1500),
        "statement timeout fired too late: {elapsed:?}"
    );

    // An autocommit statement cancelled by the server leaves
    // the session healthy and reusable.
    sql_query("SELECT 1")
        .execute(&mut conn)
        .await
        .expect("connection stays usable after statement timeout");
    assert_eq!(
        current_setting(&mut conn, "statement_timeout")
            .await
            .expect("statement_timeout setting"),
        "100ms"
    );
}

#[tokio::test]
async fn lock_timeout_cancels_a_blocked_lock_acquisition() {
    const ADVISORY_KEY: i64 = 424_242_001;

    let control_pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let database_url = database::test_database_url().expect("TEST_DATABASE_URL is set");

    // One second gives the condition poll ample opportunity to
    // observe the queued victim before the server cancels it.
    let settings = DbPoolSettings {
        lock_timeout: Some(Duration::from_secs(1)),
        ..disabled_settings()
    };
    let pool = create_pool_with_settings(&database_url, 2, &settings).expect("pool builds");

    let mut blocker = pool.get().await.expect("blocker checkout");
    sql_query("BEGIN")
        .execute(&mut blocker)
        .await
        .expect("blocker BEGIN");
    sql_query(format!("SELECT pg_advisory_xact_lock({ADVISORY_KEY})"))
        .execute(&mut blocker)
        .await
        .expect("blocker advisory lock");
    let blocker_pid: PidRow = sql_query("SELECT pg_backend_pid() AS pid")
        .get_result(&mut blocker)
        .await
        .expect("blocker pid");

    let victim_pool = pool.clone();
    let victim = tokio::spawn(async move {
        let mut conn = victim_pool.get().await.expect("victim checkout");
        sql_query("BEGIN")
            .execute(&mut conn)
            .await
            .expect("victim BEGIN");
        sql_query(format!("SELECT pg_advisory_xact_lock({ADVISORY_KEY})"))
            .execute(&mut conn)
            .await
    });

    let queued = wait_for_lock_waiter(
        &control_pool,
        blocker_pid.pid,
        "%pg_advisory_xact_lock%",
    )
    .await;
    let victim_result = victim.await.expect("victim task finished");

    sql_query("ROLLBACK")
        .execute(&mut blocker)
        .await
        .expect("blocker ROLLBACK");
    drop(blocker);

    assert!(queued, "victim never queued on the advisory lock");
    let error = victim_result.expect_err("lock_timeout must cancel the victim");
    let message = database_error_message(&error);
    assert!(
        message.contains("canceling statement due to lock timeout"),
        "unexpected error: {message}"
    );
}

#[tokio::test]
async fn pool_wait_timeout_bounds_checkout_when_the_pool_is_exhausted() {
    let _control_pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let database_url = database::test_database_url().expect("TEST_DATABASE_URL is set");

    let settings = DbPoolSettings {
        pool_wait_timeout: Some(Duration::from_millis(150)),
        ..disabled_settings()
    };
    let pool = create_pool_with_settings(&database_url, 1, &settings).expect("pool builds");

    let held = pool.get().await.expect("first checkout");

    let started = Instant::now();
    let result = pool.get().await;
    let elapsed = started.elapsed();

    match result {
        Err(deadpool::managed::PoolError::Timeout(deadpool::managed::TimeoutType::Wait)) => {}
        Err(other) => panic!("expected pool wait timeout, got: {other:?}"),
        Ok(_) => panic!("second checkout must time out while the only connection is held"),
    }
    assert!(
        (Duration::from_millis(50)..Duration::from_secs(5)).contains(&elapsed),
        "wait timeout elapsed out of range: {elapsed:?}"
    );

    drop(held);
    let mut conn = pool
        .get()
        .await
        .expect("checkout succeeds after the held connection is returned");
    sql_query("SELECT 1")
        .execute(&mut conn)
        .await
        .expect("pool still serves queries");
}

#[tokio::test]
async fn cancelling_a_checkout_mid_transaction_releases_its_locks() {
    const ADVISORY_KEY: i64 = 424_242_002;

    let control_pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let database_url = database::test_database_url().expect("TEST_DATABASE_URL is set");

    // The legacy constructor builds the same hardened pool.
    let pool = create_pool_with_max_size(&database_url, 1).expect("pool builds");

    let (locked_tx, locked_rx) = tokio::sync::oneshot::channel::<i32>();
    let holder_pool = pool.clone();
    let holder = tokio::spawn(async move {
        let mut conn = holder_pool.get().await.expect("holder checkout");
        sql_query("BEGIN")
            .execute(&mut conn)
            .await
            .expect("holder BEGIN");
        sql_query(format!("SELECT pg_advisory_xact_lock({ADVISORY_KEY})"))
            .execute(&mut conn)
            .await
            .expect("holder advisory lock");
        let pid_row: PidRow = sql_query("SELECT pg_backend_pid() AS pid")
            .get_result(&mut conn)
            .await
            .expect("holder pid");
        let _ = locked_tx.send(pid_row.pid);
        std::future::pending::<()>().await;
    });

    let holder_pid = locked_rx.await.expect("holder acquired the advisory lock");
    let observed = wait_for_idle_in_transaction(&control_pool, holder_pid).await;

    // Simulate HTTP timeout / disconnect / task abort landing
    // while the transaction is open: the future holding the
    // checkout is dropped without COMMIT or ROLLBACK.
    holder.abort();
    let _ = holder.await;

    let reacquired = acquire_advisory_lock_with_retries(&pool, ADVISORY_KEY).await;

    assert!(observed, "holder transaction never observed open");
    assert!(
        reacquired,
        "abandoned transaction lock was not released by pool recycling"
    );
}

#[tokio::test]
async fn idle_in_transaction_timeout_terminates_a_stalled_transaction() {
    const ADVISORY_KEY: i64 = 424_242_003;

    let control_pool = database::setup()
        .await
        .expect("Failed to connect to test database");
    let database_url = database::test_database_url().expect("TEST_DATABASE_URL is set");

    let settings = DbPoolSettings {
        idle_in_transaction_timeout: Some(Duration::from_millis(200)),
        ..disabled_settings()
    };
    let pool = create_pool_with_settings(&database_url, 1, &settings).expect("pool builds");

    let mut conn = pool.get().await.expect("checkout");
    sql_query("BEGIN").execute(&mut conn).await.expect("BEGIN");
    sql_query(format!("SELECT pg_advisory_xact_lock({ADVISORY_KEY})"))
        .execute(&mut conn)
        .await
        .expect("advisory lock");
    let pid_row: PidRow = sql_query("SELECT pg_backend_pid() AS pid")
        .get_result(&mut conn)
        .await
        .expect("backend pid");

    // The transaction now stalls (no further statements); the
    // server-side idle timeout terminates the backend.
    let backend_exited = wait_for_backend_exit(&control_pool, pid_row.pid).await;

    let query_after_timeout = sql_query("SELECT 1").execute(&mut conn).await;
    drop(conn);

    assert!(backend_exited, "stalled backend was not terminated");
    assert!(
        query_after_timeout.is_err(),
        "terminated connection must not serve queries"
    );

    // The pool replaces the dead connection on the next
    // checkout, and the terminated transaction's lock is gone.
    let mut conn = pool.get().await.expect("replacement checkout");
    sql_query("SELECT 1")
        .execute(&mut conn)
        .await
        .expect("replacement connection works");
    drop(conn);
    assert!(acquire_advisory_lock_with_retries(&pool, ADVISORY_KEY).await);
}
