use std::sync::Arc;

use diesel::{
    prelude::*,
    sql_query,
    sql_types::{Integer, Jsonb, Text, Uuid as SqlUuid},
};
use diesel_async::RunQueryDsl;
use serde_json::Value;
use uuid::Uuid;

use crate::{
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

/// Runs an at-least-once Product outbox relay. Claims are committed before
/// dispatch, and acknowledgements are fenced by the claim token.
pub async fn run_sellable_item_lifecycle_relay(
    pool: DbPool,
    dispatcher: Arc<dyn SellableItemRegistry>,
) {
    loop {
        match dispatch_batch(&pool, dispatcher.as_ref()).await {
            Ok(0) => tokio::time::sleep(std::time::Duration::from_secs(1)).await,
            Ok(_) => {}
            Err(error) => {
                tracing::error!(error = %error, "Sellable-item lifecycle relay batch failed");
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            }
        }
    }
}

async fn dispatch_batch(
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
        SET claimed_until = NOW() + INTERVAL '30 seconds',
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
                        mark_delivered(pool, row.id, row.claim_token).await?;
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

async fn mark_delivered(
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
                ELSE NOW() + make_interval(secs => LEAST(300, power(2, LEAST($3, 8))::integer + floor(random() * 3)::integer)))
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
