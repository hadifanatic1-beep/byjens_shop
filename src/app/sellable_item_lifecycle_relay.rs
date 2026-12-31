use std::sync::Arc;

use diesel::{
    prelude::*,
    sql_query,
    sql_types::{BigInt, Integer, Jsonb, Nullable, SmallInt, Text, Uuid as SqlUuid},
};
use diesel_async::RunQueryDsl;
use serde_json::Value;
use uuid::Uuid;

use crate::{
    features::inventory::application::ports::InventoryRepository,
    integrations::sellable_item::{SellableItemLifecycleEvent, SellableItemRegistry},
    shared::database::DbPool,
};

#[derive(QueryableByName)]
struct ClaimedOutboxEvent {
    #[diesel(sql_type = SqlUuid)]
    id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    claim_token: Uuid,
    #[diesel(sql_type = Jsonb)]
    payload: Value,
    #[diesel(sql_type = Integer)]
    attempts: i32,
}

#[derive(QueryableByName)]
struct LatestLifecycleSnapshot {
    #[diesel(sql_type = SqlUuid)]
    subject_id: Uuid,
    #[diesel(sql_type = SmallInt)]
    subject_revision: i16,
    #[diesel(sql_type = Jsonb)]
    payload: Value,
}

#[derive(QueryableByName)]
struct OutboxHealth {
    #[diesel(sql_type = BigInt)]
    pending_count: i64,
    #[diesel(sql_type = Nullable<BigInt>)]
    oldest_pending_seconds: Option<i64>,
    #[diesel(sql_type = BigInt)]
    dead_letter_count: i64,
}

/// Runs an at-least-once Product outbox relay and periodically reconciles
/// Inventory against Product's latest delivered lifecycle facts.
pub async fn run_sellable_item_lifecycle_relay(
    pool: DbPool,
    dispatcher: Arc<dyn SellableItemRegistry>,
    inventory_repository: Arc<dyn InventoryRepository>,
) {
    let mut reconciliation_interval = tokio::time::interval(std::time::Duration::from_secs(300));
    let mut health_interval = tokio::time::interval(std::time::Duration::from_secs(60));
    reconciliation_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    health_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = reconciliation_interval.tick() => {
                match reconcile_sellable_item_lifecycle_snapshots(&pool, inventory_repository.as_ref()).await {
                    Ok((checked, repaired)) => {
                        tracing::info!(
                            checked,
                            repaired,
                            "Sellable-item lifecycle reconciliation completed"
                        );
                    }
                    Err(error) => {
                        tracing::error!(error = %error, "Sellable-item lifecycle reconciliation failed");
                    }
                }
            }
            _ = health_interval.tick() => {
                if let Err(error) = report_sellable_item_lifecycle_outbox_health(&pool).await {
                    tracing::warn!(error = %error, "Could not read lifecycle outbox health");
                }
            }
            result = dispatch_sellable_item_lifecycle_batch(&pool, dispatcher.as_ref()) => {
                match result {
                    Ok(0) => tokio::time::sleep(std::time::Duration::from_secs(1)).await,
                    Ok(_) => {}
                    Err(error) => {
                        tracing::error!(error = %error, "Sellable-item lifecycle relay batch failed");
                        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    }
                }
            }
        }
    }
}

pub async fn dispatch_sellable_item_lifecycle_batch(
    pool: &DbPool,
    dispatcher: &dyn SellableItemRegistry,
) -> Result<usize, Box<dyn std::error::Error + Send + Sync>> {
    let mut conn = pool.get().await?;
    let claimed = sql_query(
        r#"
        WITH candidates AS (
            SELECT id
            FROM product_sellable_item_outbox
            WHERE delivered_at IS NULL
              AND dead_lettered_at IS NULL
              AND available_at <= NOW()
              AND (claimed_until IS NULL OR claimed_until <= NOW())
            ORDER BY available_at, occurred_at, id
            LIMIT $1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE product_sellable_item_outbox AS outbox
        SET claimed_until = NOW() + INTERVAL '5 minutes',
            claim_token = gen_random_uuid(),
            attempts = outbox.attempts + 1
        FROM candidates
        WHERE outbox.id = candidates.id
        RETURNING outbox.id, outbox.claim_token, outbox.payload, outbox.attempts
        "#,
    )
    .bind::<Integer, _>(16)
    .load::<ClaimedOutboxEvent>(&mut conn)
    .await?;

    let count = claimed.len();
    // The claim statement has committed. Release the Product connection
    // before calling Inventory so the two local transactions never share
    // a checked-out connection (or hold Product locks during dispatch).
    drop(conn);

    for row in claimed {
        let delivery = serde_json::from_value::<SellableItemLifecycleEvent>(row.payload)
            .map_err(|error| format!("invalid lifecycle event payload: {error}"));

        match delivery {
            Ok(event) => {
                match tokio::time::timeout(
                    std::time::Duration::from_secs(10),
                    dispatcher.apply_lifecycle_event(event),
                )
                .await
                {
                    Ok(Ok(())) => {
                        acknowledge_sellable_item_lifecycle_event(pool, row.id, row.claim_token)
                            .await?;
                    }
                    Ok(Err(error)) => {
                        mark_failed(
                            pool,
                            row.id,
                            row.claim_token,
                            row.attempts,
                            &error.to_string(),
                        )
                        .await?;
                    }
                    Err(_) => {
                        mark_failed(
                            pool,
                            row.id,
                            row.claim_token,
                            row.attempts,
                            "Inventory lifecycle dispatch timed out",
                        )
                        .await?;
                    }
                }
            }
            Err(error) => {
                mark_failed(pool, row.id, row.claim_token, row.attempts, &error).await?;
            }
        }
    }

    Ok(count)
}

/// Replays the latest delivered Product fact only when Inventory is missing
/// or behind. This repair path deliberately bypasses the inbox: it is a
/// snapshot reconciliation, not another delivery of the original event.
pub async fn reconcile_sellable_item_lifecycle_snapshots(
    pool: &DbPool,
    inventory_repository: &dyn InventoryRepository,
) -> Result<(usize, usize), Box<dyn std::error::Error + Send + Sync>> {
    const PAGE_SIZE: i32 = 500;
    let mut cursor: Option<Uuid> = None;
    let mut checked = 0;
    let mut repaired = 0;

    loop {
        let mut conn = pool.get().await?;
        let snapshots = sql_query(
            r#"
            SELECT latest.subject_id, latest.subject_revision, latest.payload
            FROM (
                SELECT DISTINCT ON (subject_id)
                    subject_id, subject_revision, payload, delivered_at
                FROM product_sellable_item_outbox
                ORDER BY subject_id, subject_revision DESC
            ) AS latest
            WHERE latest.delivered_at IS NOT NULL
              AND ($1::uuid IS NULL OR latest.subject_id > $1)
            ORDER BY latest.subject_id
            LIMIT $2
            "#,
        )
        .bind::<Nullable<SqlUuid>, _>(cursor)
        .bind::<Integer, _>(PAGE_SIZE)
        .load::<LatestLifecycleSnapshot>(&mut conn)
        .await?;
        drop(conn);

        if snapshots.is_empty() {
            break;
        }

        let page_len = snapshots.len();
        let next_cursor = snapshots.last().map(|snapshot| snapshot.subject_id);

        for snapshot in snapshots {
            let event = match serde_json::from_value::<SellableItemLifecycleEvent>(snapshot.payload)
            {
                Ok(event) => event,
                Err(error) => {
                    tracing::error!(error = %error, "Invalid lifecycle snapshot in Product outbox");
                    continue;
                }
            };
            if event.reference.value() != snapshot.subject_id
                || i16::from(event.revision) != snapshot.subject_revision
            {
                tracing::error!(
                    subject_id = %snapshot.subject_id,
                    subject_revision = snapshot.subject_revision,
                    "Lifecycle outbox columns do not match the event payload"
                );
                continue;
            }
            checked += 1;

            let current = match inventory_repository
                .find_inventory_item_by_sellable_item(event.reference)
                .await
            {
                Ok(current) => current,
                Err(error) => {
                    tracing::warn!(
                        reference = %event.reference.value(),
                        error = %error,
                        "Could not read Inventory lifecycle snapshot"
                    );
                    continue;
                }
            };

            let is_behind = current
                .as_ref()
                .is_none_or(|item| item.lifecycle_revision() < event.revision);
            if !is_behind {
                continue;
            }

            match inventory_repository
                .reconcile_lifecycle_event(event.clone())
                .await
            {
                Ok(()) => repaired += 1,
                Err(error) => tracing::warn!(
                    reference = %event.reference.value(),
                    error = %error,
                    "Could not repair Inventory lifecycle snapshot"
                ),
            }
        }

        if page_len < PAGE_SIZE as usize {
            break;
        }
        cursor = next_cursor;
    }

    Ok((checked, repaired))
}

pub async fn report_sellable_item_lifecycle_outbox_health(
    pool: &DbPool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut conn = pool.get().await?;
    let health = sql_query(
        r#"
        SELECT
            COUNT(*) FILTER (
                WHERE delivered_at IS NULL AND dead_lettered_at IS NULL
            )::BIGINT AS pending_count,
            EXTRACT(EPOCH FROM (
                NOW() - MIN(occurred_at) FILTER (
                    WHERE delivered_at IS NULL AND dead_lettered_at IS NULL
                )
            ))::BIGINT AS oldest_pending_seconds,
            COUNT(*) FILTER (WHERE dead_lettered_at IS NOT NULL)::BIGINT
                AS dead_letter_count
        FROM product_sellable_item_outbox
        "#,
    )
    .get_result::<OutboxHealth>(&mut conn)
    .await?;

    tracing::info!(
        pending_count = health.pending_count,
        oldest_pending_seconds = health.oldest_pending_seconds,
        dead_letter_count = health.dead_letter_count,
        "Sellable-item lifecycle outbox health"
    );
    Ok(())
}

pub async fn acknowledge_sellable_item_lifecycle_event(
    pool: &DbPool,
    id: Uuid,
    claim_token: Uuid,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut conn = pool.get().await?;
    sql_query(
        "UPDATE product_sellable_item_outbox
         SET delivered_at = NOW(), claimed_until = NULL, claim_token = NULL,
             last_error = NULL
         WHERE id = $1 AND claim_token = $2",
    )
    .bind::<SqlUuid, _>(id)
    .bind::<SqlUuid, _>(claim_token)
    .execute(&mut conn)
    .await?;
    Ok(())
}

async fn mark_failed(
    pool: &DbPool,
    id: Uuid,
    claim_token: Uuid,
    attempts: i32,
    error: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut conn = pool.get().await?;
    let safe_error: String = error.chars().take(500).collect();
    if attempts >= 12 {
        tracing::error!(event_id = %id, "Sellable-item lifecycle event moved to dead letter");
    }
    sql_query(
        r#"
        UPDATE product_sellable_item_outbox
        SET dead_lettered_at = CASE WHEN $3 >= 12 THEN NOW() ELSE NULL END,
            available_at = CASE
                WHEN $3 >= 12 THEN available_at
                ELSE NOW() + make_interval(secs => LEAST(300, power(2, LEAST($3, 8))::integer + floor(random() * 3)::integer))
            END,
            claimed_until = NULL,
            claim_token = NULL,
            last_error = $4
        WHERE id = $1 AND claim_token = $2
        "#,
    )
    .bind::<SqlUuid, _>(id)
    .bind::<SqlUuid, _>(claim_token)
    .bind::<Integer, _>(attempts)
    .bind::<Text, _>(&safe_error)
    .execute(&mut conn)
    .await?;
    Ok(())
}
