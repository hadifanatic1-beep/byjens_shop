//! PostgreSQL connection pool construction (diesel-async on
//! deadpool) and the centralized timeout policy for pooled
//! connections.
//!
//! Timeout responsibilities are layered so each mechanism fires
//! before the next outer one, and the innermost bounds are
//! enforced by PostgreSQL itself (session-level `SET`s applied
//! by a `post_create` hook on every new pooled connection):
//!
//! - PostgreSQL `lock_timeout` (default 10s): a single lock
//!   wait inside a statement.
//! - Deadpool pool wait timeout (default 10s): checkout waiting
//!   for a free connection.
//! - PostgreSQL `statement_timeout` (default 25s): a single
//!   statement's execution. Below the HTTP request timeout so
//!   PostgreSQL aborts a runaway statement and the resulting
//!   error is logged and mapped by the application instead of
//!   the client only seeing an opaque HTTP-layer timeout; it
//!   also bounds server-side execution after the client has
//!   abandoned the request.
//! - HTTP request timeout (`TimeoutLayer`, default 30s): the
//!   whole request handler future.
//! - PostgreSQL `idle_in_transaction_session_timeout` (default
//!   10s): an open transaction idle between statements. Also
//!   bounds how long a cancelled connection sitting in the
//!   idle pool may retain its server-side transaction and
//!   locks (see below).
//!
//! Cancellation notes (why the hooks below exist):
//!
//! Dropping a handler future (HTTP timeout, client
//! disconnect, task abort) drops the diesel-async
//! transaction future with it; no COMMIT or ROLLBACK is
//! issued by the client. Recovery then has two layers:
//!
//! - diesel-async's transaction manager wraps every
//!   BEGIN/COMMIT/ROLLBACK await in a critical section that
//!   leaves an `is_broken` flag set when the future is
//!   cancelled mid-statement, and its broken check also
//!   reports connections with a tracked open transaction.
//!   Deadpool discards such connections instead of reusing
//!   them, so TM-managed cancellation cannot leak a
//!   transaction into the pool (the discard closes the
//!   session, aborting the transaction server-side).
//! - Transactions opened outside the transaction manager
//!   (raw `BEGIN` SQL) are invisible to that tracking, and
//!   the recycle-time `SELECT 1` ping would succeed inside
//!   such a transaction. The `pre_recycle` hook therefore
//!   issues a `ROLLBACK` during recycle: outside a
//!   transaction PostgreSQL treats it as a no-op warning,
//!   inside one it closes the transaction and releases its
//!   locks before the connection is reused. A failed or
//!   timed-out rollback discards the connection instead.
//!
//! Timing matters: deadpool 0.13 runs recycle (pre-recycle
//! hooks first, then the broken check and ping) lazily
//! inside the next checkout, not when a connection is
//! returned — return only enqueues the connection (FIFO)
//! and releases a checkout permit. A cancelled connection
//! can therefore sit in the idle pool still holding its
//! server-side transaction and locks until its slot is
//! recycled (promptly, under load) or discarded.
//! `idle_in_transaction_session_timeout` bounds that
//! retention, and likewise bounds a checked-out transaction
//! whose owner stalls mid-transaction (no transaction
//! callback in this codebase awaits anything except
//! PostgreSQL itself, so legitimate idle gaps are
//! sub-second and the bound has wide headroom).
//!
//! Migrations are unaffected: bootstrap runs them on a
//! separate direct connection before the pool exists.
//!
//! Every value is overridable from the environment (see
//! `src/app/config.rs`); `0` disables the individual timeout.

use std::time::Duration;

use deadpool::Runtime;
use diesel::sql_query;
use diesel_async::{
    AsyncPgConnection, RunQueryDsl,
    pooled_connection::{
        AsyncDieselConnectionManager, PoolError,
        deadpool::{Hook, HookError, Pool},
    },
};

pub type DbPool = Pool<AsyncPgConnection>;

pub const DEFAULT_POOL_MAX_SIZE: usize = 10;

/// Default `statement_timeout` for pooled connections, in
/// seconds. All application statements are indexed point
/// operations that finish in milliseconds.
pub const DEFAULT_STATEMENT_TIMEOUT_SECS: u64 = 25;

/// Default `lock_timeout` for pooled connections, in seconds.
/// Legitimate lock waits are millisecond-scale (short
/// transactions, product-type → product → variant lock order);
/// a wait beyond this bound indicates pathological contention,
/// and failing fast keeps wait queues from piling up behind a
/// stuck lock holder.
pub const DEFAULT_LOCK_TIMEOUT_SECS: u64 = 10;

/// Default `idle_in_transaction_session_timeout`, in seconds:
/// bounds how long an open pooled transaction may sit idle
/// between statements while holding locks. Because deadpool
/// recycles lazily at checkout, this is also the bound on
/// lock retention by a cancelled connection idling in the
/// pool; legitimate in-transaction idle gaps are sub-second.
pub const DEFAULT_IDLE_IN_TRANSACTION_TIMEOUT_SECS: u64 = 10;

/// Default deadpool checkout wait timeout, in seconds. Applies
/// per `pool.get()` call; sequential checkouts within one
/// request each get a fresh budget.
pub const DEFAULT_POOL_WAIT_TIMEOUT_SECS: u64 = 10;

/// Default deadpool connection-create timeout, in seconds.
pub const DEFAULT_POOL_CREATE_TIMEOUT_SECS: u64 = 10;

/// Default deadpool recycle timeout, in seconds. Bounds the
/// ping-based health check on connection return (the rollback
/// hook below carries its own bound as well).
pub const DEFAULT_POOL_RECYCLE_TIMEOUT_SECS: u64 = 10;

/// Fallback bound for the pool maintenance hooks when the
/// recycle timeout is disabled. Deadpool does not wrap hook
/// execution in the recycle timeout, so the hooks always
/// carry an internal bound.
const FALLBACK_HOOK_TIMEOUT: Duration = Duration::from_secs(10);

/// The PostgreSQL `statement_timeout`-family settings take
/// int4 milliseconds; clamp configured durations to that range
/// so an oversized environment value cannot turn into a
/// failed `SET` (which would make every pooled connection
/// unusable).
const MAX_PG_TIMEOUT_MS: u128 = i32::MAX as u128;

/// Centralized timeout policy for the connection pool.
///
/// `None` disables the individual timeout: PostgreSQL session
/// parameters are then not `SET` (PostgreSQL's own default is
/// "no limit") and deadpool waits without a deadline. Only
/// disable deliberately; the defaults bound every layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DbPoolSettings {
    /// PostgreSQL `statement_timeout` (per statement).
    pub statement_timeout: Option<Duration>,
    /// PostgreSQL `lock_timeout` (per lock wait).
    pub lock_timeout: Option<Duration>,
    /// PostgreSQL `idle_in_transaction_session_timeout`.
    pub idle_in_transaction_timeout: Option<Duration>,
    /// Deadpool timeout for waiting on a free connection.
    pub pool_wait_timeout: Option<Duration>,
    /// Deadpool timeout for establishing a new connection.
    pub pool_create_timeout: Option<Duration>,
    /// Deadpool timeout for the recycle health check.
    pub pool_recycle_timeout: Option<Duration>,
}

impl Default for DbPoolSettings {
    fn default() -> Self {
        Self::from_secs(
            DEFAULT_STATEMENT_TIMEOUT_SECS,
            DEFAULT_LOCK_TIMEOUT_SECS,
            DEFAULT_IDLE_IN_TRANSACTION_TIMEOUT_SECS,
            DEFAULT_POOL_WAIT_TIMEOUT_SECS,
            DEFAULT_POOL_CREATE_TIMEOUT_SECS,
            DEFAULT_POOL_RECYCLE_TIMEOUT_SECS,
        )
    }
}

impl DbPoolSettings {
    /// Build settings from whole-second environment values;
    /// `0` disables the corresponding timeout.
    pub fn from_secs(
        statement_timeout_secs: u64,
        lock_timeout_secs: u64,
        idle_in_transaction_timeout_secs: u64,
        pool_wait_timeout_secs: u64,
        pool_create_timeout_secs: u64,
        pool_recycle_timeout_secs: u64,
    ) -> Self {
        Self {
            statement_timeout: secs_to_duration(statement_timeout_secs),
            lock_timeout: secs_to_duration(lock_timeout_secs),
            idle_in_transaction_timeout: secs_to_duration(idle_in_transaction_timeout_secs),
            pool_wait_timeout: secs_to_duration(pool_wait_timeout_secs),
            pool_create_timeout: secs_to_duration(pool_create_timeout_secs),
            pool_recycle_timeout: secs_to_duration(pool_recycle_timeout_secs),
        }
    }

    /// Bound applied to the maintenance hooks (session `SET`s
    /// and the recycle `ROLLBACK`): deadpool does not wrap
    /// hook execution in the recycle timeout, so the hooks
    /// enforce this bound themselves via
    /// `tokio::time::timeout`.
    fn hook_timeout(&self) -> Duration {
        self.pool_recycle_timeout.unwrap_or(FALLBACK_HOOK_TIMEOUT)
    }

    /// Session-level `SET` statements applied to every new
    /// pooled connection by the `post_create` hook. Bare
    /// integers are milliseconds for all three parameters.
    fn session_statements(&self) -> Vec<String> {
        let mut statements = Vec::new();
        if let Some(timeout) = self.statement_timeout {
            statements.push(format!(
                "SET statement_timeout = {}",
                pg_timeout_ms(timeout)
            ));
        }
        if let Some(timeout) = self.lock_timeout {
            statements.push(format!("SET lock_timeout = {}", pg_timeout_ms(timeout)));
        }
        if let Some(timeout) = self.idle_in_transaction_timeout {
            statements.push(format!(
                "SET idle_in_transaction_session_timeout = {}",
                pg_timeout_ms(timeout)
            ));
        }
        statements
    }
}

fn secs_to_duration(secs: u64) -> Option<Duration> {
    (secs > 0).then_some(Duration::from_secs(secs))
}

fn pg_timeout_ms(timeout: Duration) -> u128 {
    timeout.as_millis().min(MAX_PG_TIMEOUT_MS)
}

/// Run one pool maintenance query with a hard deadline,
/// mapping failures onto deadpool hook errors (which discard
/// the connection instead of returning it to the pool).
async fn run_hook_query(
    conn: &mut AsyncPgConnection,
    sql: &str,
    timeout: Duration,
) -> Result<(), HookError> {
    match tokio::time::timeout(timeout, sql_query(sql).execute(&mut *conn)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) => {
            // Deadpool discards the connection on hook failure
            // without logging; warn here so discards driven by
            // this hook stay observable.
            tracing::warn!("pool maintenance query failed ({sql}): {error}");
            Err(HookError::Backend(PoolError::QueryError(error)))
        }
        Err(_) => {
            tracing::warn!("pool maintenance query timed out after {timeout:?}: {sql}");
            Err(HookError::Message(
                format!("pool maintenance query timed out after {timeout:?}: {sql}").into(),
            ))
        }
    }
}

pub fn create_pool(database_url: &str) -> Result<DbPool, String> {
    create_pool_with_max_size(database_url, DEFAULT_POOL_MAX_SIZE)
}

pub fn create_pool_with_max_size(database_url: &str, max_size: usize) -> Result<DbPool, String> {
    create_pool_with_settings(database_url, max_size, &DbPoolSettings::default())
}

pub fn create_pool_with_settings(
    database_url: &str,
    max_size: usize,
    settings: &DbPoolSettings,
) -> Result<DbPool, String> {
    let config = AsyncDieselConnectionManager::<AsyncPgConnection>::new(database_url);
    let hook_timeout = settings.hook_timeout();
    let session_statements = settings.session_statements();

    let mut builder = Pool::builder(config)
        .max_size(max_size.max(1))
        .runtime(Runtime::Tokio1)
        .wait_timeout(settings.pool_wait_timeout)
        .create_timeout(settings.pool_create_timeout)
        .recycle_timeout(settings.pool_recycle_timeout)
        .pre_recycle(Hook::async_fn(move |conn, _metrics| {
            Box::pin(async move {
                // Close any transaction PostgreSQL still holds
                // on this session (see module docs): a no-op
                // warning when there is none, and a rollback
                // releasing all locks when client-side future
                // cancellation left one open. Runs during
                // recycle — inside the next checkout — not at
                // return time. On failure the hook error
                // discards the connection.
                run_hook_query(conn, "ROLLBACK", hook_timeout).await
            })
        }));

    if !session_statements.is_empty() {
        builder = builder.post_create(Hook::async_fn(move |conn, _metrics| {
            let session_statements = session_statements.clone();
            Box::pin(async move {
                for statement in &session_statements {
                    run_hook_query(conn, statement, hook_timeout).await?;
                }
                Ok(())
            })
        }));
    }

    builder.build().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_secs_disables_the_timeout() {
        assert_eq!(secs_to_duration(0), None);
        assert_eq!(secs_to_duration(7), Some(Duration::from_secs(7)));
    }

    #[test]
    fn defaults_match_the_documented_layering() {
        let settings = DbPoolSettings::default();
        assert_eq!(
            settings.statement_timeout,
            Some(Duration::from_secs(DEFAULT_STATEMENT_TIMEOUT_SECS))
        );
        assert_eq!(
            settings.lock_timeout,
            Some(Duration::from_secs(DEFAULT_LOCK_TIMEOUT_SECS))
        );
        assert_eq!(
            settings.idle_in_transaction_timeout,
            Some(Duration::from_secs(
                DEFAULT_IDLE_IN_TRANSACTION_TIMEOUT_SECS
            ))
        );
        assert_eq!(
            settings.pool_wait_timeout,
            Some(Duration::from_secs(DEFAULT_POOL_WAIT_TIMEOUT_SECS))
        );
        assert_eq!(
            settings.pool_create_timeout,
            Some(Duration::from_secs(DEFAULT_POOL_CREATE_TIMEOUT_SECS))
        );
        assert_eq!(
            settings.pool_recycle_timeout,
            Some(Duration::from_secs(DEFAULT_POOL_RECYCLE_TIMEOUT_SECS))
        );
        const {
            assert!(
                DEFAULT_LOCK_TIMEOUT_SECS <= DEFAULT_POOL_WAIT_TIMEOUT_SECS
                    && DEFAULT_POOL_WAIT_TIMEOUT_SECS < DEFAULT_STATEMENT_TIMEOUT_SECS
            );
        }
    }

    #[test]
    fn pg_timeout_ms_clamps_to_the_int4_range() {
        assert_eq!(pg_timeout_ms(Duration::from_millis(42)), 42);
        assert_eq!(
            pg_timeout_ms(Duration::from_secs(u64::MAX)),
            MAX_PG_TIMEOUT_MS
        );
    }

    #[test]
    fn session_statements_skip_disabled_timeouts() {
        let settings = DbPoolSettings {
            statement_timeout: Some(Duration::from_secs(7)),
            lock_timeout: None,
            idle_in_transaction_timeout: Some(Duration::from_millis(250)),
            pool_wait_timeout: None,
            pool_create_timeout: None,
            pool_recycle_timeout: None,
        };
        assert_eq!(
            settings.session_statements(),
            vec![
                "SET statement_timeout = 7000".to_owned(),
                "SET idle_in_transaction_session_timeout = 250".to_owned(),
            ]
        );
        assert_eq!(
            DbPoolSettings {
                pool_recycle_timeout: None,
                ..settings
            }
            .hook_timeout(),
            FALLBACK_HOOK_TIMEOUT
        );
    }

    #[test]
    fn from_secs_maps_zero_to_none() {
        let settings = DbPoolSettings::from_secs(0, 3, 0, 5, 0, 10);
        assert_eq!(settings.statement_timeout, None);
        assert_eq!(settings.lock_timeout, Some(Duration::from_secs(3)));
        assert_eq!(settings.idle_in_transaction_timeout, None);
        assert_eq!(settings.pool_wait_timeout, Some(Duration::from_secs(5)));
        assert_eq!(settings.pool_create_timeout, None);
        assert_eq!(settings.pool_recycle_timeout, Some(Duration::from_secs(10)));
    }
}
