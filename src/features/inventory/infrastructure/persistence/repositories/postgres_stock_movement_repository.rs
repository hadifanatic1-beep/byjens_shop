use async_trait::async_trait;
use chrono::{DateTime, Utc};
use diesel::{
    prelude::*,
    result::{DatabaseErrorKind, Error as DieselError},
    sql_query,
    sql_types::{BigInt, Nullable, Text, Timestamptz, Uuid as SqlUuid},
};
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::inventory::{
        application::ports::{
            MovementOperation, StockMovementDraft, StockMovementRepository,
            StockMovementRepositoryError, StockMovementResult,
        },
        domain::{
            InventoryItemId, InventoryItemStatus, MovementReasonCode, MovementSource,
            MovementSourceType, StockLevel, StockMovement, StockMovementId, StockMovementType,
            WarehouseId, WarehouseStatus,
        },
    },
    shared::database::DbPool,
};

#[derive(Clone)]
pub struct PostgresStockMovementRepository {
    pool: DbPool,
}

impl PostgresStockMovementRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[derive(QueryableByName)]
struct StatusRow {
    #[diesel(sql_type = Text)]
    status: String,
}

#[derive(QueryableByName)]
struct StockLevelRow {
    #[diesel(sql_type = SqlUuid)]
    inventory_item_id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    warehouse_id: Uuid,
    #[diesel(sql_type = BigInt)]
    on_hand_quantity: i64,
    #[diesel(sql_type = BigInt)]
    reserved_quantity: i64,
    #[diesel(sql_type = BigInt)]
    last_movement_sequence: i64,
    #[diesel(sql_type = Timestamptz)]
    updated_at: DateTime<Utc>,
}

#[derive(QueryableByName)]
struct MovementRow {
    #[diesel(sql_type = SqlUuid)]
    id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    inventory_item_id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    warehouse_id: Uuid,
    #[diesel(sql_type = BigInt)]
    sequence: i64,
    #[diesel(sql_type = Text)]
    movement_type: String,
    #[diesel(sql_type = BigInt)]
    quantity_delta: i64,
    #[diesel(sql_type = BigInt)]
    quantity_before: i64,
    #[diesel(sql_type = BigInt)]
    quantity_after: i64,
    #[diesel(sql_type = Nullable<Text>)]
    reason_code: Option<String>,
    #[diesel(sql_type = SqlUuid)]
    idempotency_key: Uuid,
    #[diesel(sql_type = Nullable<Text>)]
    source_type: Option<String>,
    #[diesel(sql_type = Nullable<SqlUuid>)]
    source_id: Option<Uuid>,
    #[diesel(sql_type = Timestamptz)]
    recorded_at: DateTime<Utc>,
}

fn pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> StockMovementRepositoryError {
    tracing::error!("Inventory movement pool checkout failed: {error}");
    StockMovementRepositoryError::Storage(Box::new(error))
}

fn db_error(error: DieselError) -> StockMovementRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info)
            if info.constraint_name()
                == Some("uq_inventory_stock_movements_idempotency_key") =>
        {
            StockMovementRepositoryError::IdempotencyConflict
        }
        other => {
            tracing::error!("Inventory movement database operation failed: {other}");
            StockMovementRepositoryError::Storage(Box::new(other))
        }
    }
}

impl From<DieselError> for StockMovementRepositoryError {
    fn from(error: DieselError) -> Self {
        db_error(error)
    }
}

fn map_level(row: StockLevelRow) -> Result<StockLevel, StockMovementRepositoryError> {
    StockLevel::reconstitute(
        InventoryItemId::from_uuid(row.inventory_item_id),
        WarehouseId::from_uuid(row.warehouse_id),
        row.on_hand_quantity,
        row.reserved_quantity,
        row.last_movement_sequence,
        row.updated_at,
    )
    .map_err(|error| StockMovementRepositoryError::InvalidStoredData(error.to_string()))
}

fn map_movement(row: MovementRow) -> Result<StockMovement, StockMovementRepositoryError> {
    let movement_type = StockMovementType::parse(&row.movement_type).ok_or_else(|| {
        StockMovementRepositoryError::InvalidStoredData("Unknown movement type".into())
    })?;
    let reason_code = row
        .reason_code
        .map(MovementReasonCode::new)
        .transpose()
        .map_err(|error| StockMovementRepositoryError::InvalidStoredData(error.to_string()))?;
    let source = match (row.source_type, row.source_id) {
        (None, None) => None,
        (Some(source_type), Some(source_id)) => Some(MovementSource::new(
            MovementSourceType::new(source_type).map_err(|error| {
                StockMovementRepositoryError::InvalidStoredData(error.to_string())
            })?,
            source_id,
        )),
        _ => {
            return Err(StockMovementRepositoryError::InvalidStoredData(
                "Incomplete movement source".into(),
            ));
        }
    };

    StockMovement::reconstitute(
        StockMovementId::from_uuid(row.id),
        InventoryItemId::from_uuid(row.inventory_item_id),
        WarehouseId::from_uuid(row.warehouse_id),
        row.sequence,
        movement_type,
        row.quantity_delta,
        row.quantity_before,
        row.quantity_after,
        reason_code,
        row.idempotency_key,
        source,
        row.recorded_at,
    )
    .map_err(|error| StockMovementRepositoryError::InvalidStoredData(error.to_string()))
}

async fn movement_by_key(
    connection: &mut diesel_async::AsyncPgConnection,
    key: Uuid,
) -> Result<Option<StockMovement>, StockMovementRepositoryError> {
    let row = sql_query(
        "SELECT id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta, quantity_before, quantity_after, reason_code, idempotency_key, source_type, source_id, recorded_at FROM inventory_stock_movements WHERE idempotency_key = $1",
    )
    .bind::<SqlUuid, _>(key)
    .get_result::<MovementRow>(connection)
    .await
    .optional()
    .map_err(db_error)?;
    row.map(map_movement).transpose()
}

async fn level_by_pair(
    connection: &mut diesel_async::AsyncPgConnection,
    item: InventoryItemId,
    warehouse: WarehouseId,
) -> Result<StockLevel, StockMovementRepositoryError> {
    let row = sql_query(
        "SELECT inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, last_movement_sequence, updated_at FROM inventory_stock_levels WHERE inventory_item_id = $1 AND warehouse_id = $2",
    )
    .bind::<SqlUuid, _>(item.value())
    .bind::<SqlUuid, _>(warehouse.value())
    .get_result::<StockLevelRow>(connection)
    .await
    .map_err(db_error)?;
    map_level(row)
}

fn same_command(movement: &StockMovement, draft: &StockMovementDraft) -> bool {
    movement.inventory_item_id() == draft.inventory_item_id
        && movement.warehouse_id() == draft.warehouse_id
        && movement.movement_type() == draft.operation.movement_type()
        && movement.quantity_delta() == draft.quantity_delta
        && movement.reason_code() == draft.reason_code.as_ref()
        && movement.source() == draft.source.as_ref()
}

async fn replay(
    connection: &mut diesel_async::AsyncPgConnection,
    movement: StockMovement,
    draft: &StockMovementDraft,
) -> Result<StockMovementResult, StockMovementRepositoryError> {
    if !same_command(&movement, draft) {
        return Err(StockMovementRepositoryError::IdempotencyConflict);
    }

    Ok(StockMovementResult {
        movement,
        stock_level: level_by_pair(
            connection,
            draft.inventory_item_id,
            draft.warehouse_id,
        )
        .await?,
        replayed: true,
    })
}

#[async_trait]
impl StockMovementRepository for PostgresStockMovementRepository {
    async fn record_movement(
        &self,
        draft: StockMovementDraft,
    ) -> Result<StockMovementResult, StockMovementRepositoryError> {
        // Replays remain valid after a later retirement/deactivation.
        {
            let mut connection = self.pool.get().await.map_err(pool_error)?;
            if let Some(movement) =
                movement_by_key(&mut connection, draft.idempotency_key).await?
            {
                return replay(&mut connection, movement, &draft).await;
            }
        }

        let mut connection = self.pool.get().await.map_err(pool_error)?;
        let result = connection
            .transaction::<_, StockMovementRepositoryError, _>(async |connection| {
                // Stable lock order: InventoryItem -> Warehouse -> StockLevel.
                let item = sql_query(
                    "SELECT status FROM inventory_items WHERE id = $1 FOR SHARE",
                )
                .bind::<SqlUuid, _>(draft.inventory_item_id.value())
                .get_result::<StatusRow>(connection)
                .await
                .optional()?
                .ok_or(StockMovementRepositoryError::InventoryItemNotFound)?;

                match InventoryItemStatus::parse(&item.status) {
                    Some(InventoryItemStatus::Active) => {}
                    Some(InventoryItemStatus::Retired) => {
                        return Err(StockMovementRepositoryError::InventoryItemRetired);
                    }
                    None => {
                        return Err(StockMovementRepositoryError::InvalidStoredData(
                            "Unknown inventory item status".into(),
                        ));
                    }
                }

                let warehouse = sql_query(
                    "SELECT status FROM warehouses WHERE id = $1 FOR SHARE",
                )
                .bind::<SqlUuid, _>(draft.warehouse_id.value())
                .get_result::<StatusRow>(connection)
                .await
                .optional()?
                .ok_or(StockMovementRepositoryError::WarehouseNotFound)?;

                match WarehouseStatus::parse(&warehouse.status) {
                    Some(WarehouseStatus::Active) => {}
                    Some(WarehouseStatus::Inactive) => {
                        return Err(StockMovementRepositoryError::WarehouseInactive);
                    }
                    None => {
                        return Err(StockMovementRepositoryError::InvalidStoredData(
                            "Unknown warehouse status".into(),
                        ));
                    }
                }

                sql_query(
                    "INSERT INTO inventory_stock_levels (inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, last_movement_sequence, updated_at) VALUES ($1, $2, 0, 0, 0, $3) ON CONFLICT (inventory_item_id, warehouse_id) DO NOTHING",
                )
                .bind::<SqlUuid, _>(draft.inventory_item_id.value())
                .bind::<SqlUuid, _>(draft.warehouse_id.value())
                .bind::<Timestamptz, _>(Utc::now())
                .execute(connection)
                .await?;

                let row = sql_query(
                    "SELECT inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, last_movement_sequence, updated_at FROM inventory_stock_levels WHERE inventory_item_id = $1 AND warehouse_id = $2 FOR UPDATE",
                )
                .bind::<SqlUuid, _>(draft.inventory_item_id.value())
                .bind::<SqlUuid, _>(draft.warehouse_id.value())
                .get_result::<StockLevelRow>(connection)
                .await?;
                let level = map_level(row)?;

                // Re-check after the row lock to serialize same-pair duplicate requests.
                if let Some(movement) =
                    movement_by_key(connection, draft.idempotency_key).await?
                {
                    return replay(connection, movement, &draft).await;
                }

                let after = level
                    .on_hand_quantity()
                    .checked_add(draft.quantity_delta)
                    .ok_or_else(|| {
                        StockMovementRepositoryError::InvalidMovement(
                            "Quantity arithmetic overflow".into(),
                        )
                    })?;
                if after < level.reserved_quantity() {
                    return Err(StockMovementRepositoryError::InsufficientAvailableStock);
                }

                let sequence = level
                    .last_movement_sequence()
                    .checked_add(1)
                    .ok_or_else(|| {
                        StockMovementRepositoryError::InvalidMovement(
                            "Movement sequence overflow".into(),
                        )
                    })?;
                let now = Utc::now();
                let movement = StockMovement::record(
                    StockMovementId::new(),
                    draft.inventory_item_id,
                    draft.warehouse_id,
                    sequence,
                    draft.operation.movement_type(),
                    draft.quantity_delta,
                    level.on_hand_quantity(),
                    draft.reason_code.clone(),
                    draft.idempotency_key,
                    draft.source.clone(),
                    now,
                )
                .map_err(|error| {
                    StockMovementRepositoryError::InvalidMovement(error.to_string())
                })?;

                sql_query(
                    "INSERT INTO inventory_stock_movements (id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta, quantity_before, quantity_after, reason_code, idempotency_key, source_type, source_id, recorded_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
                )
                .bind::<SqlUuid, _>(movement.id().value())
                .bind::<SqlUuid, _>(movement.inventory_item_id().value())
                .bind::<SqlUuid, _>(movement.warehouse_id().value())
                .bind::<BigInt, _>(movement.sequence())
                .bind::<Text, _>(movement.movement_type().as_str())
                .bind::<BigInt, _>(movement.quantity_delta())
                .bind::<BigInt, _>(movement.quantity_before())
                .bind::<BigInt, _>(movement.quantity_after())
                .bind::<Nullable<Text>, _>(movement.reason_code().map(|value| value.as_str()))
                .bind::<SqlUuid, _>(movement.idempotency_key())
                .bind::<Nullable<Text>, _>(
                    movement.source().map(|value| value.source_type().as_str()),
                )
                .bind::<Nullable<SqlUuid>, _>(
                    movement.source().map(|value| value.source_id()),
                )
                .bind::<Timestamptz, _>(movement.recorded_at())
                .execute(connection)
                .await?;

                sql_query(
                    "UPDATE inventory_stock_levels SET on_hand_quantity = $3, last_movement_sequence = $4, updated_at = $5 WHERE inventory_item_id = $1 AND warehouse_id = $2",
                )
                .bind::<SqlUuid, _>(draft.inventory_item_id.value())
                .bind::<SqlUuid, _>(draft.warehouse_id.value())
                .bind::<BigInt, _>(movement.quantity_after())
                .bind::<BigInt, _>(movement.sequence())
                .bind::<Timestamptz, _>(now)
                .execute(connection)
                .await?;

                let updated = StockLevel::reconstitute(
                    draft.inventory_item_id,
                    draft.warehouse_id,
                    movement.quantity_after(),
                    level.reserved_quantity(),
                    movement.sequence(),
                    now,
                )
                .map_err(|error| {
                    StockMovementRepositoryError::InvalidStoredData(error.to_string())
                })?;

                Ok(StockMovementResult {
                    movement,
                    stock_level: updated,
                    replayed: false,
                })
            })
            .await;

        match result {
            Ok(value) => Ok(value),
            Err(StockMovementRepositoryError::IdempotencyConflict) => {
                // A globally duplicated key can race across different stock pairs.
                let mut connection = self.pool.get().await.map_err(pool_error)?;
                let winner = movement_by_key(&mut connection, draft.idempotency_key)
                    .await?
                    .ok_or_else(|| {
                        StockMovementRepositoryError::Storage(
                            "Idempotency winner was not found after conflict".into(),
                        )
                    })?;
                replay(&mut connection, winner, &draft).await
            }
            Err(error) => Err(error),
        }
    }
}
