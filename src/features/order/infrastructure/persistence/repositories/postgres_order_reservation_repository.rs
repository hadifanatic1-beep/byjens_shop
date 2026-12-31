use async_trait::async_trait;
use chrono::{DateTime, Utc};
use diesel::{prelude::*, result::Error as DieselError, sql_query, sql_types};
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::order::application::ports::{
        ClaimedOrderReservation, OrderItemReservationStatus, OrderReservationAttemptStatus,
        OrderReservationCompletion, OrderReservationLine, OrderReservationRepository,
        OrderReservationRepositoryError,
    },
    shared::database::DbPool,
};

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
        attempt.warehouse_code,
        attempt.status,
        attempt.reservation_expires_at,
        attempt.claim_token,
        attempt.claimed_until
"#;

#[derive(Debug, QueryableByName)]
struct OrderReservationOrderRow {
    #[diesel(sql_type = sql_types::Nullable<sql_types::Timestamptz>)]
    reservation_expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, QueryableByName)]
struct OrderReservationItemSeed {
    #[diesel(sql_type = sql_types::Uuid)]
    id: Uuid,
    #[diesel(sql_type = sql_types::BigInt)]
    quantity: i64,
}

#[derive(Debug, QueryableByName)]
struct OrderReservationAttemptWarehouseRow {
    #[diesel(sql_type = sql_types::Varchar)]
    warehouse_code: String,
}

#[derive(Debug, QueryableByName)]
struct ClaimedAttemptRow {
    #[diesel(sql_type = sql_types::Uuid)]
    order_id: Uuid,
    #[diesel(sql_type = sql_types::Varchar)]
    warehouse_code: String,
    #[diesel(sql_type = sql_types::Varchar)]
    status: String,
    #[diesel(sql_type = sql_types::Timestamptz)]
    reservation_expires_at: DateTime<Utc>,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Uuid>)]
    claim_token: Option<Uuid>,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Timestamptz>)]
    claimed_until: Option<DateTime<Utc>>,
}

#[derive(Debug, QueryableByName)]
struct LeaseDeadlineRow {
    #[diesel(sql_type = sql_types::Timestamptz)]
    claimed_until: DateTime<Utc>,
}

#[derive(Debug, QueryableByName)]
struct OrderReservationLineRow {
    #[diesel(sql_type = sql_types::Uuid)]
    order_item_id: Uuid,
    #[diesel(sql_type = sql_types::Uuid)]
    product_id: Uuid,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Uuid>)]
    variant_id: Option<Uuid>,
    #[diesel(sql_type = sql_types::BigInt)]
    quantity: i64,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Uuid>)]
    inventory_item_id: Option<Uuid>,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Uuid>)]
    reservation_id: Option<Uuid>,
    #[diesel(sql_type = sql_types::Uuid)]
    idempotency_key: Uuid,
    #[diesel(sql_type = sql_types::Uuid)]
    release_idempotency_key: Uuid,
    #[diesel(sql_type = sql_types::Varchar)]
    status: String,
}

#[derive(Clone)]
pub struct PostgresOrderReservationRepository {
    pool: DbPool,
}

impl PostgresOrderReservationRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    async fn load_claim_lines(
        conn: &mut diesel_async::AsyncPgConnection,
        order_id: Uuid,
    ) -> Result<Vec<OrderReservationLine>, OrderReservationRepositoryError> {
        let rows = sql_query(
            "SELECT
                reservation.order_item_id,
                item.product_id,
                item.variant_id,
                reservation.quantity,
                reservation.inventory_item_id,
                reservation.reservation_id,
                reservation.idempotency_key,
                reservation.release_idempotency_key,
                reservation.status
             FROM order_item_reservations AS reservation
             INNER JOIN order_items AS item
                ON item.id = reservation.order_item_id
             WHERE reservation.order_id = $1
             ORDER BY reservation.order_item_id",
        )
        .bind::<sql_types::Uuid, _>(order_id)
        .load::<OrderReservationLineRow>(conn)
        .await
        .map_err(map_database_error)?;

        rows.into_iter()
            .map(|row| {
                let status = match row.status.as_str() {
                    "pending" => OrderItemReservationStatus::Pending,
                    "reserved" => OrderItemReservationStatus::Reserved,
                    "release_pending" => OrderItemReservationStatus::ReleasePending,
                    "released" => OrderItemReservationStatus::Released,
                    "failed" => OrderItemReservationStatus::Failed,
                    other => {
                        return Err(OrderReservationRepositoryError::InvalidStoredData(format!(
                            "Unknown order item reservation status: {other}"
                        )));
                    }
                };

                if row.quantity <= 0 {
                    return Err(OrderReservationRepositoryError::InvalidStoredData(
                        "Order item reservation quantity must be positive".to_owned(),
                    ));
                }

                Ok(OrderReservationLine {
                    order_item_id: row.order_item_id,
                    product_id: row.product_id,
                    variant_id: row.variant_id,
                    quantity: row.quantity,
                    inventory_item_id: row.inventory_item_id,
                    reservation_id: row.reservation_id,
                    idempotency_key: row.idempotency_key,
                    release_idempotency_key: row.release_idempotency_key,
                    status,
                })
            })
            .collect()
    }

    async fn execute_claim_update(
        &self,
        sql: &str,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Option<Uuid>,
        extra_text: Option<&str>,
    ) -> Result<(), OrderReservationRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let result = conn
            .transaction::<_, DieselError, _>(async |conn| {
                // Lock the attempt before touching a line. This is the
                // fencing point: a stale worker cannot mutate line state
                // after another worker has reclaimed the expired lease.
                let _locked_order_id = sql_query(
                    "SELECT order_id AS id
                     FROM order_reservation_attempts
                     WHERE order_id = $1
                       AND claim_token = $2
                       AND status IN ('reserving', 'compensating')
                     FOR UPDATE",
                )
                .bind::<sql_types::Uuid, _>(order_id)
                .bind::<sql_types::Uuid, _>(claim_token)
                .get_result::<OrderReservationIdRow>(conn)
                .await?
                .id;

                let affected = match (order_item_id, extra_text) {
                    (Some(item_id), Some(text)) => {
                        sql_query(sql)
                            .bind::<sql_types::Uuid, _>(order_id)
                            .bind::<sql_types::Uuid, _>(claim_token)
                            .bind::<sql_types::Uuid, _>(item_id)
                            .bind::<sql_types::Text, _>(text)
                            .execute(conn)
                            .await?
                    }
                    (Some(item_id), None) => {
                        sql_query(sql)
                            .bind::<sql_types::Uuid, _>(order_id)
                            .bind::<sql_types::Uuid, _>(claim_token)
                            .bind::<sql_types::Uuid, _>(item_id)
                            .execute(conn)
                            .await?
                    }
                    (None, Some(text)) => {
                        sql_query(sql)
                            .bind::<sql_types::Uuid, _>(order_id)
                            .bind::<sql_types::Uuid, _>(claim_token)
                            .bind::<sql_types::Text, _>(text)
                            .execute(conn)
                            .await?
                    }
                    (None, None) => {
                        sql_query(sql)
                            .bind::<sql_types::Uuid, _>(order_id)
                            .bind::<sql_types::Uuid, _>(claim_token)
                            .execute(conn)
                            .await?
                    }
                };

                if affected == 0 {
                    return Err(DieselError::NotFound);
                }
                Ok(())
            })
            .await;

        match result {
            Ok(()) => Ok(()),
            Err(DieselError::NotFound) => Err(OrderReservationRepositoryError::LeaseLost),
            Err(error) => Err(map_database_error(error)),
        }
    }
}

fn map_database_error(error: DieselError) -> OrderReservationRepositoryError {
    match error {
        DieselError::NotFound => OrderReservationRepositoryError::OrderNotFound,
        DieselError::RollbackTransaction => OrderReservationRepositoryError::Conflict,
        other => {
            tracing::error!("Order reservation database operation failed: {other}");
            OrderReservationRepositoryError::Storage(other.to_string())
        }
    }
}

fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> OrderReservationRepositoryError {
    tracing::error!("Failed to get Order reservation database connection: {error}");
    OrderReservationRepositoryError::Storage(error.to_string())
}

#[async_trait]
impl OrderReservationRepository for PostgresOrderReservationRepository {
    async fn initialize(
        &self,
        order_id: Uuid,
        warehouse_code: &str,
    ) -> Result<(), OrderReservationRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let order = sql_query("SELECT reservation_expires_at FROM orders WHERE id = $1")
            .bind::<sql_types::Uuid, _>(order_id)
            .get_result::<OrderReservationOrderRow>(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?
            .ok_or(OrderReservationRepositoryError::OrderNotFound)?;

        let reservation_expires_at = order.reservation_expires_at.ok_or_else(|| {
            OrderReservationRepositoryError::InvalidStoredData(
                "Order has no reservation expiry timestamp".to_owned(),
            )
        })?;

        let items = sql_query(
            "SELECT id, quantity
             FROM order_items
             WHERE order_id = $1
             ORDER BY id",
        )
        .bind::<sql_types::Uuid, _>(order_id)
        .load::<OrderReservationItemSeed>(&mut conn)
        .await
        .map_err(map_database_error)?;

        if items.is_empty() {
            return Err(OrderReservationRepositoryError::InvalidStoredData(
                "Cannot initialize reservations for an order without items".to_owned(),
            ));
        }

        let line_keys: Vec<(Uuid, Uuid)> = items
            .iter()
            .map(|_| (Uuid::new_v4(), Uuid::new_v4()))
            .collect();

        conn.transaction::<_, DieselError, _>(async |conn| {
            // Serialize initialization for this order. The order snapshot is
            // immutable after creation, but this also closes the race between
            // two first-time checkout workers.
            let _locked_order_id = sql_query("SELECT id FROM orders WHERE id = $1 FOR UPDATE")
                .bind::<sql_types::Uuid, _>(order_id)
                .get_result::<OrderReservationIdRow>(conn)
                .await?
                .id;

            sql_query(
                "INSERT INTO order_reservation_attempts (
                    order_id, warehouse_code, reservation_expires_at
                 ) VALUES ($1, $2, $3)
                 ON CONFLICT (order_id) DO NOTHING",
            )
            .bind::<sql_types::Uuid, _>(order_id)
            .bind::<sql_types::Varchar, _>(warehouse_code)
            .bind::<sql_types::Timestamptz, _>(reservation_expires_at)
            .execute(conn)
            .await?;

            let attempt = sql_query(
                "SELECT warehouse_code
                 FROM order_reservation_attempts
                 WHERE order_id = $1
                 FOR UPDATE",
            )
            .bind::<sql_types::Uuid, _>(order_id)
            .get_result::<OrderReservationAttemptWarehouseRow>(conn)
            .await?;

            if attempt.warehouse_code != warehouse_code {
                return Err(DieselError::RollbackTransaction);
            }

            for (item, (idempotency_key, release_idempotency_key)) in
                items.iter().zip(line_keys.iter())
            {
                sql_query(
                    "INSERT INTO order_item_reservations (
                        order_item_id, order_id, idempotency_key,
                        release_idempotency_key, quantity, status
                     ) VALUES ($1, $2, $3, $4, $5, 'pending')
                     ON CONFLICT (order_item_id) DO NOTHING",
                )
                .bind::<sql_types::Uuid, _>(item.id)
                .bind::<sql_types::Uuid, _>(order_id)
                .bind::<sql_types::Uuid, _>(*idempotency_key)
                .bind::<sql_types::Uuid, _>(*release_idempotency_key)
                .bind::<sql_types::BigInt, _>(item.quantity)
                .execute(conn)
                .await?;
            }

            Ok(())
        })
        .await
        .map_err(map_database_error)
    }

    async fn claim_next(
        &self,
        lease: std::time::Duration,
    ) -> Result<Option<ClaimedOrderReservation>, OrderReservationRepositoryError> {
        let lease_seconds = i64::try_from(lease.as_secs())
            .ok()
            .filter(|seconds| *seconds > 0)
            .ok_or(OrderReservationRepositoryError::InvalidLeaseDuration)?;

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let token = Uuid::new_v4();

        let Some(attempt) = sql_query(CLAIM_NEXT_RESERVATION_ATTEMPT)
            .bind::<sql_types::Uuid, _>(token)
            .bind::<sql_types::BigInt, _>(lease_seconds)
            .get_result::<ClaimedAttemptRow>(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?
        else {
            return Ok(None);
        };

        let claim_token = attempt.claim_token.ok_or_else(|| {
            OrderReservationRepositoryError::InvalidStoredData(
                "Claimed reservation attempt has no claim token".to_owned(),
            )
        })?;
        let claimed_until = attempt.claimed_until.ok_or_else(|| {
            OrderReservationRepositoryError::InvalidStoredData(
                "Claimed reservation attempt has no lease deadline".to_owned(),
            )
        })?;
        let status = match attempt.status.as_str() {
            "reserving" => OrderReservationAttemptStatus::Reserving,
            "compensating" => OrderReservationAttemptStatus::Compensating,
            other => {
                return Err(OrderReservationRepositoryError::InvalidStoredData(format!(
                    "Unexpected claimed reservation attempt status: {other}"
                )));
            }
        };

        let lines = Self::load_claim_lines(&mut conn, attempt.order_id).await?;
        if lines.is_empty() {
            return Err(OrderReservationRepositoryError::InvalidStoredData(
                "Claimed reservation attempt has no order item intents".to_owned(),
            ));
        }

        Ok(Some(ClaimedOrderReservation {
            order_id: attempt.order_id,
            warehouse_code: attempt.warehouse_code,
            reservation_expires_at: attempt.reservation_expires_at,
            claim_token,
            claimed_until,
            status,
            lines,
        }))
    }

    async fn renew_claim(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        lease: std::time::Duration,
    ) -> Result<DateTime<Utc>, OrderReservationRepositoryError> {
        let lease_seconds = i64::try_from(lease.as_secs())
            .ok()
            .filter(|seconds| *seconds > 0)
            .ok_or(OrderReservationRepositoryError::InvalidLeaseDuration)?;

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        sql_query(
            "UPDATE order_reservation_attempts
             SET claimed_until = NOW() + make_interval(secs => $3::double precision),
                 updated_at = NOW()
             WHERE order_id = $1
               AND claim_token = $2
               AND claimed_until > NOW()
               AND status IN ('reserving', 'compensating')
             RETURNING claimed_until",
        )
        .bind::<sql_types::Uuid, _>(order_id)
        .bind::<sql_types::Uuid, _>(claim_token)
        .bind::<sql_types::BigInt, _>(lease_seconds)
        .get_result::<LeaseDeadlineRow>(&mut conn)
        .await
        .map(|row| row.claimed_until)
        .map_err(|error| match error {
            DieselError::NotFound => OrderReservationRepositoryError::LeaseLost,
            other => map_database_error(other),
        })
    }

    async fn record_reserved(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Uuid,
        inventory_item_id: Uuid,
        reservation_id: Uuid,
    ) -> Result<(), OrderReservationRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let result = conn
            .transaction::<_, DieselError, _>(async |conn| {
                let _locked_order_id = sql_query(
                    "SELECT order_id AS id
                     FROM order_reservation_attempts
                     WHERE order_id = $1
                       AND claim_token = $2
                       AND status = 'reserving'
                     FOR UPDATE",
                )
                .bind::<sql_types::Uuid, _>(order_id)
                .bind::<sql_types::Uuid, _>(claim_token)
                .get_result::<OrderReservationIdRow>(conn)
                .await?
                .id;

                let affected = sql_query(
                    "UPDATE order_item_reservations AS line
                     SET inventory_item_id = $4,
                         reservation_id = $5,
                         status = 'reserved',
                         last_error = NULL,
                         updated_at = NOW()
                     WHERE line.order_id = $1
                       AND line.order_item_id = $2
                       AND line.status IN ('pending', 'reserved')
                       AND (line.reservation_id IS NULL OR line.reservation_id = $5)
                       AND (line.inventory_item_id IS NULL OR line.inventory_item_id = $4)
                       AND EXISTS (
                           SELECT 1 FROM order_reservation_attempts AS attempt
                           WHERE attempt.order_id = $1
                             AND attempt.claim_token = $3
                             AND attempt.claimed_until > NOW()
                             AND attempt.status = 'reserving'
                       )",
                )
                .bind::<sql_types::Uuid, _>(order_id)
                .bind::<sql_types::Uuid, _>(order_item_id)
                .bind::<sql_types::Uuid, _>(claim_token)
                .bind::<sql_types::Uuid, _>(inventory_item_id)
                .bind::<sql_types::Uuid, _>(reservation_id)
                .execute(conn)
                .await?;

                if affected == 0 {
                    return Err(DieselError::NotFound);
                }
                Ok(())
            })
            .await;

        match result {
            Ok(()) => Ok(()),
            Err(DieselError::NotFound) => Err(OrderReservationRepositoryError::LeaseLost),
            Err(error) => Err(map_database_error(error)),
        }
    }

    async fn begin_compensation(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
    ) -> Result<(), OrderReservationRepositoryError> {
        self.execute_claim_update(
            "UPDATE order_reservation_attempts
             SET status = 'compensating', updated_at = NOW()
             WHERE order_id = $1
               AND claim_token = $2
               AND claimed_until > NOW()
               AND status IN ('reserving', 'compensating')",
            order_id,
            claim_token,
            None,
            None,
        )
        .await
    }

    async fn mark_release_pending(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Uuid,
    ) -> Result<(), OrderReservationRepositoryError> {
        self.execute_claim_update(
            "UPDATE order_item_reservations AS line
             SET status = 'release_pending', updated_at = NOW()
             WHERE line.order_id = $1
               AND line.order_item_id = $3
               AND line.status IN ('reserved', 'release_pending')
               AND line.reservation_id IS NOT NULL
               AND EXISTS (
                   SELECT 1 FROM order_reservation_attempts AS attempt
                   WHERE attempt.order_id = $1
                     AND attempt.claim_token = $2
                     AND attempt.claimed_until > NOW()
                     AND attempt.status = 'compensating'
               )",
            order_id,
            claim_token,
            Some(order_item_id),
            None,
        )
        .await
    }

    async fn record_released(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Uuid,
    ) -> Result<(), OrderReservationRepositoryError> {
        self.execute_claim_update(
            "UPDATE order_item_reservations AS line
             SET status = 'released', last_error = NULL, updated_at = NOW()
             WHERE line.order_id = $1
               AND line.order_item_id = $3
               AND line.status IN ('release_pending', 'released')
               AND EXISTS (
                   SELECT 1 FROM order_reservation_attempts AS attempt
                   WHERE attempt.order_id = $1
                     AND attempt.claim_token = $2
                     AND attempt.claimed_until > NOW()
                     AND attempt.status = 'compensating'
               )",
            order_id,
            claim_token,
            Some(order_item_id),
            None,
        )
        .await
    }

    async fn record_line_failed(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        order_item_id: Uuid,
        reason: &str,
    ) -> Result<(), OrderReservationRepositoryError> {
        self.execute_claim_update(
            "UPDATE order_item_reservations AS line
             SET status = 'failed', last_error = $4, updated_at = NOW()
             WHERE line.order_id = $1
               AND line.order_item_id = $3
               AND line.status IN ('pending', 'failed')
               AND line.reservation_id IS NULL
               AND EXISTS (
                   SELECT 1 FROM order_reservation_attempts AS attempt
                   WHERE attempt.order_id = $1
                     AND attempt.claim_token = $2
                     AND attempt.claimed_until > NOW()
                     AND attempt.status = 'reserving'
               )",
            order_id,
            claim_token,
            Some(order_item_id),
            Some(reason),
        )
        .await
    }

    async fn complete(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        completion: OrderReservationCompletion,
    ) -> Result<(), OrderReservationRepositoryError> {
        let (terminal_status, attempt_status, line_predicate) = match completion {
            OrderReservationCompletion::Reserved => {
                ("reserved", "reserving", "line.status <> 'reserved'")
            }
            OrderReservationCompletion::Compensated => (
                "failed",
                "compensating",
                "line.status NOT IN ('released', 'failed')",
            ),
        };

        let sql = format!(
            "UPDATE order_reservation_attempts AS attempt
             SET status = $3,
                 claim_token = NULL,
                 claimed_until = NULL,
                 last_error = NULL,
                 updated_at = NOW()
             WHERE attempt.order_id = $1
               AND attempt.claim_token = $2
               AND attempt.claimed_until > NOW()
               AND attempt.status = $4
               AND NOT EXISTS (
                   SELECT 1 FROM order_item_reservations AS line
                   WHERE line.order_id = $1
                     AND {line_predicate}
               )"
        );

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let result = conn
            .transaction::<_, DieselError, _>(async |conn| {
                let affected = sql_query(sql)
                    .bind::<sql_types::Uuid, _>(order_id)
                    .bind::<sql_types::Uuid, _>(claim_token)
                    .bind::<sql_types::Varchar, _>(terminal_status)
                    .bind::<sql_types::Varchar, _>(attempt_status)
                    .execute(conn)
                    .await?;

                if affected == 0 {
                    return Err(DieselError::NotFound);
                }

                if completion == OrderReservationCompletion::Compensated {
                    sql_query(
                        "UPDATE orders
                         SET status = CASE
                                 WHEN reservation_expires_at <= NOW() THEN 'expired'
                                 ELSE 'cancelled'
                             END,
                             updated_at = GREATEST(updated_at, NOW())
                         WHERE id = $1 AND status = 'pending_payment'",
                    )
                    .bind::<sql_types::Uuid, _>(order_id)
                    .execute(conn)
                    .await?;
                }

                Ok(())
            })
            .await;

        match result {
            Ok(()) => Ok(()),
            Err(DieselError::NotFound) => Err(OrderReservationRepositoryError::LeaseLost),
            Err(error) => Err(map_database_error(error)),
        }
    }

    async fn release_claim(
        &self,
        order_id: Uuid,
        claim_token: Uuid,
        last_error: &str,
    ) -> Result<(), OrderReservationRepositoryError> {
        self.execute_claim_update(
            "UPDATE order_reservation_attempts
             SET claim_token = NULL,
                 claimed_until = NULL,
                 next_attempt_at = NOW() + make_interval(
                     secs => LEAST(300, power(2, LEAST(attempt_count, 8)))::double precision
                 ),
                 last_error = $3,
                 updated_at = NOW()
             WHERE order_id = $1
               AND claim_token = $2
               AND claimed_until > NOW()
               AND status IN ('reserving', 'compensating')",
            order_id,
            claim_token,
            None,
            Some(last_error),
        )
        .await
    }
}

#[derive(Debug, QueryableByName)]
struct OrderReservationIdRow {
    #[diesel(sql_type = sql_types::Uuid)]
    id: Uuid,
}
