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
            ChangeStockReservation, CreateStockReservation, StockReservationCommandResult,
            StockReservationRepository, StockReservationRepositoryError,
        },
        domain::{
            InventoryItemId, InventoryItemStatus, MovementReasonCode, MovementSource,
            MovementSourceType, ReservationEventKind, ReservationReferenceType, StockLevel,
            StockMovement, StockMovementId, StockMovementType, StockReservation,
            StockReservationId, StockReservationStatus, WarehouseId, WarehouseStatus,
        },
    },
    shared::database::DbPool,
};

#[derive(Clone)]
pub struct PostgresStockReservationRepository {
    pool: DbPool,
}

impl PostgresStockReservationRepository {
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
struct ReservationRow {
    #[diesel(sql_type = SqlUuid)]
    id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    inventory_item_id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    warehouse_id: Uuid,
    #[diesel(sql_type = Text)]
    reference_type: String,
    #[diesel(sql_type = SqlUuid)]
    reference_id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    idempotency_key: Uuid,
    #[diesel(sql_type = BigInt)]
    quantity: i64,
    #[diesel(sql_type = BigInt)]
    fulfilled_quantity: i64,
    #[diesel(sql_type = BigInt)]
    released_quantity: i64,
    #[diesel(sql_type = BigInt)]
    expired_quantity: i64,
    #[diesel(sql_type = Text)]
    status: String,
    #[diesel(sql_type = Nullable<Timestamptz>)]
    expires_at: Option<DateTime<Utc>>,
    #[diesel(sql_type = Timestamptz)]
    created_at: DateTime<Utc>,
    #[diesel(sql_type = Timestamptz)]
    updated_at: DateTime<Utc>,
}

#[derive(QueryableByName)]
struct DueReservationIdRow {
    #[diesel(sql_type = SqlUuid)]
    id: Uuid,
}

#[derive(QueryableByName)]
struct ReservationScopeRow {
    #[diesel(sql_type = SqlUuid)]
    inventory_item_id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    warehouse_id: Uuid,
}

#[derive(QueryableByName)]
struct EventRow {
    #[diesel(sql_type = SqlUuid)]
    reservation_id: Uuid,
    #[diesel(sql_type = Text)]
    event_type: String,
    #[diesel(sql_type = BigInt)]
    quantity: i64,
}

#[derive(QueryableByName)]
struct SequenceRow {
    #[diesel(sql_type = BigInt)]
    sequence: i64,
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
) -> StockReservationRepositoryError {
    tracing::error!("Inventory reservation pool checkout failed: {error}");
    StockReservationRepositoryError::Storage(Box::new(error))
}

fn db_error(error: DieselError) -> StockReservationRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info)
            if matches!(
                info.constraint_name(),
                Some("uq_inventory_stock_reservations_idempotency_key")
                    | Some("uq_inventory_stock_reservation_events_idempotency_key")
                    | Some("uq_inventory_stock_movements_idempotency_key")
            ) =>
        {
            StockReservationRepositoryError::IdempotencyConflict
        }
        other => {
            tracing::error!("Inventory reservation database operation failed: {other}");
            StockReservationRepositoryError::Storage(Box::new(other))
        }
    }
}

impl From<DieselError> for StockReservationRepositoryError {
    fn from(error: DieselError) -> Self {
        db_error(error)
    }
}

const RESERVATION_SELECT: &str = "SELECT id, inventory_item_id, warehouse_id, reference_type, reference_id, idempotency_key, quantity, fulfilled_quantity, released_quantity, expired_quantity, status, expires_at, created_at, updated_at FROM inventory_stock_reservations";

fn map_level(row: StockLevelRow) -> Result<StockLevel, StockReservationRepositoryError> {
    StockLevel::reconstitute(
        InventoryItemId::from_uuid(row.inventory_item_id),
        WarehouseId::from_uuid(row.warehouse_id),
        row.on_hand_quantity,
        row.reserved_quantity,
        row.last_movement_sequence,
        row.updated_at,
    )
    .map_err(|error| StockReservationRepositoryError::InvalidStoredData(error.to_string()))
}

fn map_reservation(
    row: ReservationRow,
) -> Result<StockReservation, StockReservationRepositoryError> {
    let reference_type = ReservationReferenceType::new(row.reference_type)
        .map_err(|error| StockReservationRepositoryError::InvalidStoredData(error.to_string()))?;
    let status = StockReservationStatus::parse(&row.status).ok_or_else(|| {
        StockReservationRepositoryError::InvalidStoredData("Unknown reservation status".into())
    })?;
    StockReservation::reconstitute(
        StockReservationId::from_uuid(row.id),
        InventoryItemId::from_uuid(row.inventory_item_id),
        WarehouseId::from_uuid(row.warehouse_id),
        reference_type,
        row.reference_id,
        row.idempotency_key,
        row.quantity,
        row.fulfilled_quantity,
        row.released_quantity,
        row.expired_quantity,
        status,
        row.expires_at,
        row.created_at,
        row.updated_at,
    )
    .map_err(|error| StockReservationRepositoryError::InvalidStoredData(error.to_string()))
}

fn map_movement(row: MovementRow) -> Result<StockMovement, StockReservationRepositoryError> {
    let movement_type = StockMovementType::parse(&row.movement_type).ok_or_else(|| {
        StockReservationRepositoryError::InvalidStoredData("Unknown movement type".into())
    })?;
    let reason_code = row
        .reason_code
        .map(MovementReasonCode::new)
        .transpose()
        .map_err(|error| StockReservationRepositoryError::InvalidStoredData(error.to_string()))?;
    let source = match (row.source_type, row.source_id) {
        (None, None) => None,
        (Some(kind), Some(id)) => Some(MovementSource::new(
            MovementSourceType::new(kind).map_err(|error| {
                StockReservationRepositoryError::InvalidStoredData(error.to_string())
            })?,
            id,
        )),
        _ => {
            return Err(StockReservationRepositoryError::InvalidStoredData(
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
    .map_err(|error| StockReservationRepositoryError::InvalidStoredData(error.to_string()))
}

async fn reservation_by_id(
    connection: &mut diesel_async::AsyncPgConnection,
    id: Uuid,
    for_update: bool,
) -> Result<StockReservation, StockReservationRepositoryError> {
    let suffix = if for_update { " FOR UPDATE" } else { "" };
    let row = sql_query(format!("{RESERVATION_SELECT} WHERE id = $1{suffix}"))
        .bind::<SqlUuid, _>(id)
        .get_result::<ReservationRow>(connection)
        .await
        .optional()?
        .ok_or(StockReservationRepositoryError::ReservationNotFound)?;
    map_reservation(row)
}

async fn reservation_by_key(
    connection: &mut diesel_async::AsyncPgConnection,
    key: Uuid,
) -> Result<Option<StockReservation>, StockReservationRepositoryError> {
    let row = sql_query(format!("{RESERVATION_SELECT} WHERE idempotency_key = $1"))
        .bind::<SqlUuid, _>(key)
        .get_result::<ReservationRow>(connection)
        .await
        .optional()?;
    row.map(map_reservation).transpose()
}

async fn reservation_scope(
    connection: &mut diesel_async::AsyncPgConnection,
    id: Uuid,
) -> Result<(InventoryItemId, WarehouseId), StockReservationRepositoryError> {
    let row = sql_query(
        "SELECT inventory_item_id, warehouse_id FROM inventory_stock_reservations WHERE id = $1",
    )
    .bind::<SqlUuid, _>(id)
    .get_result::<ReservationScopeRow>(connection)
    .await
    .optional()?
    .ok_or(StockReservationRepositoryError::ReservationNotFound)?;
    Ok((
        InventoryItemId::from_uuid(row.inventory_item_id),
        WarehouseId::from_uuid(row.warehouse_id),
    ))
}

async fn level_by_pair(
    connection: &mut diesel_async::AsyncPgConnection,
    item: InventoryItemId,
    warehouse: WarehouseId,
    for_update: bool,
) -> Result<StockLevel, StockReservationRepositoryError> {
    let suffix = if for_update { " FOR UPDATE" } else { "" };
    let row = sql_query(format!(
        "SELECT inventory_item_id, warehouse_id, on_hand_quantity, reserved_quantity, last_movement_sequence, updated_at FROM inventory_stock_levels WHERE inventory_item_id = $1 AND warehouse_id = $2{suffix}"
    ))
    .bind::<SqlUuid, _>(item.value())
    .bind::<SqlUuid, _>(warehouse.value())
    .get_result::<StockLevelRow>(connection)
    .await
    .optional()?
    .ok_or(StockReservationRepositoryError::InsufficientAvailableStock)?;
    map_level(row)
}

async fn event_by_key(
    connection: &mut diesel_async::AsyncPgConnection,
    key: Uuid,
) -> Result<Option<EventRow>, StockReservationRepositoryError> {
    sql_query(
        "SELECT reservation_id, event_type, quantity FROM inventory_stock_reservation_events WHERE idempotency_key = $1",
    )
    .bind::<SqlUuid, _>(key)
    .get_result::<EventRow>(connection)
    .await
    .optional()
    .map_err(Into::into)
}

async fn movement_by_key(
    connection: &mut diesel_async::AsyncPgConnection,
    key: Uuid,
) -> Result<Option<StockMovement>, StockReservationRepositoryError> {
    let row = sql_query(
        "SELECT id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta, quantity_before, quantity_after, reason_code, idempotency_key, source_type, source_id, recorded_at FROM inventory_stock_movements WHERE idempotency_key = $1",
    )
    .bind::<SqlUuid, _>(key)
    .get_result::<MovementRow>(connection)
    .await
    .optional()?;
    row.map(map_movement).transpose()
}

async fn lock_item_and_warehouse(
    connection: &mut diesel_async::AsyncPgConnection,
    item_id: InventoryItemId,
    warehouse_id: WarehouseId,
    require_active: bool,
) -> Result<(), StockReservationRepositoryError> {
    let item = sql_query("SELECT status FROM inventory_items WHERE id = $1 FOR SHARE")
        .bind::<SqlUuid, _>(item_id.value())
        .get_result::<StatusRow>(connection)
        .await
        .optional()?
        .ok_or(StockReservationRepositoryError::InventoryItemNotFound)?;
    match InventoryItemStatus::parse(&item.status) {
        Some(InventoryItemStatus::Active) => {}
        Some(InventoryItemStatus::Retired) if require_active => {
            return Err(StockReservationRepositoryError::InventoryItemRetired);
        }
        Some(InventoryItemStatus::Retired) => {}
        None => {
            return Err(StockReservationRepositoryError::InvalidStoredData(
                "Unknown inventory item status".into(),
            ));
        }
    }

    let warehouse = sql_query("SELECT status FROM warehouses WHERE id = $1 FOR SHARE")
        .bind::<SqlUuid, _>(warehouse_id.value())
        .get_result::<StatusRow>(connection)
        .await
        .optional()?
        .ok_or(StockReservationRepositoryError::WarehouseNotFound)?;
    match WarehouseStatus::parse(&warehouse.status) {
        Some(WarehouseStatus::Active) => {}
        Some(WarehouseStatus::Inactive) if require_active => {
            return Err(StockReservationRepositoryError::WarehouseInactive);
        }
        Some(WarehouseStatus::Inactive) => {}
        None => {
            return Err(StockReservationRepositoryError::InvalidStoredData(
                "Unknown warehouse status".into(),
            ));
        }
    }
    Ok(())
}

fn same_create(reservation: &StockReservation, command: &CreateStockReservation) -> bool {
    reservation.inventory_item_id() == command.inventory_item_id
        && reservation.warehouse_id() == command.warehouse_id
        && reservation.reference_type() == &command.reference_type
        && reservation.reference_id() == command.reference_id
        && reservation.quantity() == command.quantity
        && reservation.expires_at() == command.expires_at
}

fn result(
    reservation: StockReservation,
    stock_level: StockLevel,
    movement: Option<StockMovement>,
    replayed: bool,
) -> StockReservationCommandResult {
    StockReservationCommandResult {
        reservation,
        stock_level,
        movement,
        replayed,
    }
}

async fn append_event(
    connection: &mut diesel_async::AsyncPgConnection,
    reservation_id: Uuid,
    kind: ReservationEventKind,
    quantity: i64,
    remaining: i64,
    key: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StockReservationRepositoryError> {
    let sequence = sql_query(
        "SELECT COALESCE(MAX(sequence), 0) + 1 AS sequence FROM inventory_stock_reservation_events WHERE reservation_id = $1",
    )
    .bind::<SqlUuid, _>(reservation_id)
    .get_result::<SequenceRow>(connection)
    .await?
    .sequence;
    sql_query(
        "INSERT INTO inventory_stock_reservation_events (id, reservation_id, sequence, event_type, quantity, remaining_quantity, idempotency_key, occurred_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind::<SqlUuid, _>(Uuid::new_v4())
    .bind::<SqlUuid, _>(reservation_id)
    .bind::<BigInt, _>(sequence)
    .bind::<Text, _>(kind.as_str())
    .bind::<BigInt, _>(quantity)
    .bind::<BigInt, _>(remaining)
    .bind::<SqlUuid, _>(key)
    .bind::<Timestamptz, _>(now)
    .execute(connection)
    .await?;
    Ok(())
}

async fn update_reservation(
    connection: &mut diesel_async::AsyncPgConnection,
    reservation: &StockReservation,
) -> Result<(), StockReservationRepositoryError> {
    sql_query(
        "UPDATE inventory_stock_reservations SET fulfilled_quantity=$2, released_quantity=$3, expired_quantity=$4, status=$5, updated_at=$6 WHERE id=$1",
    )
    .bind::<SqlUuid, _>(reservation.id().value())
    .bind::<BigInt, _>(reservation.fulfilled_quantity())
    .bind::<BigInt, _>(reservation.released_quantity())
    .bind::<BigInt, _>(reservation.expired_quantity())
    .bind::<Text, _>(reservation.status().as_str())
    .bind::<Timestamptz, _>(reservation.updated_at())
    .execute(connection)
    .await?;
    Ok(())
}

fn map_domain_error(error: impl std::fmt::Display) -> StockReservationRepositoryError {
    StockReservationRepositoryError::InvalidReservation(error.to_string())
}

fn event_matches_command(
    event: &EventRow,
    movement_exists: bool,
    command: &ChangeStockReservation,
    fulfill: bool,
) -> bool {
    let kind_matches = if fulfill {
        matches!(
            event.event_type.as_str(),
            "partially_fulfilled" | "fulfilled" | "closed"
        )
    } else {
        matches!(
            event.event_type.as_str(),
            "partially_released" | "released" | "closed"
        )
    };
    event.reservation_id == command.reservation_id.value()
        && event.quantity == command.quantity
        && kind_matches
        && movement_exists == fulfill
}

#[async_trait]
impl StockReservationRepository for PostgresStockReservationRepository {
    async fn create_reservation(
        &self,
        command: CreateStockReservation,
    ) -> Result<StockReservationCommandResult, StockReservationRepositoryError> {
        {
            let mut conn = self.pool.get().await.map_err(pool_error)?;
            if let Some(existing) = reservation_by_key(&mut conn, command.idempotency_key).await? {
                if !same_create(&existing, &command) {
                    return Err(StockReservationRepositoryError::IdempotencyConflict);
                }
                let level = level_by_pair(
                    &mut conn,
                    command.inventory_item_id,
                    command.warehouse_id,
                    false,
                )
                .await?;
                return Ok(result(existing, level, None, true));
            }
            if event_by_key(&mut conn, command.idempotency_key)
                .await?
                .is_some()
                || movement_by_key(&mut conn, command.idempotency_key)
                    .await?
                    .is_some()
            {
                return Err(StockReservationRepositoryError::IdempotencyConflict);
            }
        }

        let mut conn = self.pool.get().await.map_err(pool_error)?;
        let tx = conn
            .transaction::<_, StockReservationRepositoryError, _>(async |conn| {
                // Global lock order: InventoryItem -> Warehouse -> StockLevel -> Reservation.
                lock_item_and_warehouse(
                    conn,
                    command.inventory_item_id,
                    command.warehouse_id,
                    true,
                )
                .await?;
                let level = level_by_pair(
                    conn,
                    command.inventory_item_id,
                    command.warehouse_id,
                    true,
                )
                .await?;

                if let Some(existing) =
                    reservation_by_key(conn, command.idempotency_key).await?
                {
                    if !same_create(&existing, &command) {
                        return Err(StockReservationRepositoryError::IdempotencyConflict);
                    }
                    return Ok(result(existing, level, None, true));
                }
                if event_by_key(conn, command.idempotency_key).await?.is_some()
                    || movement_by_key(conn, command.idempotency_key).await?.is_some()
                {
                    return Err(StockReservationRepositoryError::IdempotencyConflict);
                }

                if command.quantity > level.available_quantity() {
                    return Err(StockReservationRepositoryError::InsufficientAvailableStock);
                }
                let reserved = level
                    .reserved_quantity()
                    .checked_add(command.quantity)
                    .ok_or_else(|| {
                        StockReservationRepositoryError::InvalidReservation(
                            "Reserved quantity overflow".into(),
                        )
                    })?;
                let now = Utc::now();
                let (reservation, transition) = StockReservation::create(
                    StockReservationId::new(),
                    command.inventory_item_id,
                    command.warehouse_id,
                    command.reference_type.clone(),
                    command.reference_id,
                    command.idempotency_key,
                    command.quantity,
                    command.expires_at,
                    now,
                )
                .map_err(map_domain_error)?;

                sql_query(
                    "UPDATE inventory_stock_levels SET reserved_quantity=$3, updated_at=$4 WHERE inventory_item_id=$1 AND warehouse_id=$2",
                )
                .bind::<SqlUuid, _>(command.inventory_item_id.value())
                .bind::<SqlUuid, _>(command.warehouse_id.value())
                .bind::<BigInt, _>(reserved)
                .bind::<Timestamptz, _>(now)
                .execute(conn)
                .await?;

                sql_query(
                    "INSERT INTO inventory_stock_reservations (id, inventory_item_id, warehouse_id, reference_type, reference_id, idempotency_key, quantity, fulfilled_quantity, released_quantity, expired_quantity, status, expires_at, created_at, updated_at) VALUES ($1,$2,$3,$4,$5,$6,$7,0,0,0,'active',$8,$9,$9)",
                )
                .bind::<SqlUuid, _>(reservation.id().value())
                .bind::<SqlUuid, _>(command.inventory_item_id.value())
                .bind::<SqlUuid, _>(command.warehouse_id.value())
                .bind::<Text, _>(command.reference_type.as_str())
                .bind::<SqlUuid, _>(command.reference_id)
                .bind::<SqlUuid, _>(command.idempotency_key)
                .bind::<BigInt, _>(command.quantity)
                .bind::<Nullable<Timestamptz>, _>(command.expires_at)
                .bind::<Timestamptz, _>(now)
                .execute(conn)
                .await?;

                append_event(
                    conn,
                    reservation.id().value(),
                    transition.kind(),
                    transition.quantity(),
                    transition.remaining_quantity(),
                    command.idempotency_key,
                    now,
                )
                .await?;

                let updated = StockLevel::reconstitute(
                    command.inventory_item_id,
                    command.warehouse_id,
                    level.on_hand_quantity(),
                    reserved,
                    level.last_movement_sequence(),
                    now,
                )
                .map_err(map_domain_error)?;
                Ok(result(reservation, updated, None, false))
            })
            .await;

        match tx {
            Ok(value) => Ok(value),
            Err(StockReservationRepositoryError::IdempotencyConflict) => {
                let mut conn = self.pool.get().await.map_err(pool_error)?;
                if let Some(winner) = reservation_by_key(&mut conn, command.idempotency_key).await?
                {
                    if !same_create(&winner, &command) {
                        return Err(StockReservationRepositoryError::IdempotencyConflict);
                    }
                    let level = level_by_pair(
                        &mut conn,
                        command.inventory_item_id,
                        command.warehouse_id,
                        false,
                    )
                    .await?;
                    Ok(result(winner, level, None, true))
                } else {
                    Err(StockReservationRepositoryError::IdempotencyConflict)
                }
            }
            Err(error) => Err(error),
        }
    }

    async fn release_reservation(
        &self,
        command: ChangeStockReservation,
    ) -> Result<StockReservationCommandResult, StockReservationRepositoryError> {
        self.change_reservation(command, false).await
    }

    async fn fulfill_reservation(
        &self,
        command: ChangeStockReservation,
    ) -> Result<StockReservationCommandResult, StockReservationRepositoryError> {
        self.change_reservation(command, true).await
    }

    async fn expire_due_reservations(
        &self,
        now: DateTime<Utc>,
        limit: u32,
    ) -> Result<u64, StockReservationRepositoryError> {
        let candidates = {
            let mut connection = self.pool.get().await.map_err(pool_error)?;
            sql_query(
                "SELECT id FROM inventory_stock_reservations
                 WHERE status = 'active' AND expires_at IS NOT NULL AND expires_at <= $1
                 ORDER BY expires_at ASC, id ASC LIMIT $2",
            )
            .bind::<Timestamptz, _>(now)
            .bind::<BigInt, _>(i64::from(limit.clamp(1, 500)))
            .load::<DueReservationIdRow>(&mut connection)
            .await?
        };

        let mut expired_count = 0_u64;
        for candidate in candidates {
            if self.expire_one(candidate.id, now).await? {
                expired_count += 1;
            }
        }
        Ok(expired_count)
    }
}

impl PostgresStockReservationRepository {
    async fn change_reservation(
        &self,
        command: ChangeStockReservation,
        fulfill: bool,
    ) -> Result<StockReservationCommandResult, StockReservationRepositoryError> {
        // The reservation's stock scope is immutable; read it before taking locks.
        let (item_id, warehouse_id) = {
            let mut conn = self.pool.get().await.map_err(pool_error)?;
            reservation_scope(&mut conn, command.reservation_id.value()).await?
        };

        let mut conn = self.pool.get().await.map_err(pool_error)?;
        let tx = conn
            .transaction::<_, StockReservationRepositoryError, _>(async |conn| {
                lock_item_and_warehouse(conn, item_id, warehouse_id, fulfill).await?;
                let level = level_by_pair(conn, item_id, warehouse_id, true).await?;
                let mut reservation =
                    reservation_by_id(conn, command.reservation_id.value(), true).await?;

                if reservation.inventory_item_id() != item_id
                    || reservation.warehouse_id() != warehouse_id
                {
                    return Err(StockReservationRepositoryError::InvalidStoredData(
                        "Reservation stock scope changed".into(),
                    ));
                }

                let existing_event = event_by_key(conn, command.idempotency_key).await?;
                let existing_movement = movement_by_key(conn, command.idempotency_key).await?;
                if let Some(event) = existing_event {
                    if !event_matches_command(
                        &event,
                        existing_movement.is_some(),
                        &command,
                        fulfill,
                    ) {
                        return Err(StockReservationRepositoryError::IdempotencyConflict);
                    }
                    return Ok(result(reservation, level, existing_movement, true));
                }
                if existing_movement.is_some() {
                    return Err(StockReservationRepositoryError::IdempotencyConflict);
                }

                let now = Utc::now();
                let transition = if fulfill {
                    reservation.fulfill(command.quantity, now)
                } else {
                    reservation.release(command.quantity, now)
                }
                .map_err(|error| match error {
                    crate::features::inventory::domain::InventoryDomainError::ReservationNotActive
                    | crate::features::inventory::domain::InventoryDomainError::ReservationHasExpired
                    | crate::features::inventory::domain::InventoryDomainError::ReservationNotYetExpired
                    | crate::features::inventory::domain::InventoryDomainError::ReservationHasNoExpiry => {
                        StockReservationRepositoryError::ReservationNotActive
                    }
                    crate::features::inventory::domain::InventoryDomainError::ReservationQuantityExceeded => {
                        StockReservationRepositoryError::ReservationQuantityExceeded
                    }
                    other => map_domain_error(other),
                })?;

                let reserved = level
                    .reserved_quantity()
                    .checked_sub(command.quantity)
                    .ok_or_else(|| {
                        StockReservationRepositoryError::InvalidStoredData(
                            "Reserved quantity underflow".into(),
                        )
                    })?;

                let movement = if fulfill {
                    let sequence = level.last_movement_sequence().checked_add(1).ok_or_else(|| {
                        StockReservationRepositoryError::InvalidStoredData(
                            "Movement sequence overflow".into(),
                        )
                    })?;
                    let reason =
                        MovementReasonCode::new("reservation_fulfillment").map_err(map_domain_error)?;
                    let source_type =
                        MovementSourceType::new("stock_reservation").map_err(map_domain_error)?;
                    let source = MovementSource::new(source_type, reservation.id().value());
                    let delta = command.quantity.checked_neg().ok_or_else(|| {
                        StockReservationRepositoryError::InvalidReservation(
                            "Fulfillment quantity overflow".into(),
                        )
                    })?;
                    let movement = StockMovement::record(
                        StockMovementId::new(),
                        item_id,
                        warehouse_id,
                        sequence,
                        StockMovementType::Issue,
                        delta,
                        level.on_hand_quantity(),
                        Some(reason),
                        command.idempotency_key,
                        Some(source),
                        now,
                    )
                    .map_err(map_domain_error)?;

                    sql_query(
                        "INSERT INTO inventory_stock_movements (id, inventory_item_id, warehouse_id, sequence, movement_type, quantity_delta, quantity_before, quantity_after, reason_code, idempotency_key, source_type, source_id, recorded_at) VALUES ($1,$2,$3,$4,'issue',$5,$6,$7,$8,$9,$10,$11,$12)",
                    )
                    .bind::<SqlUuid, _>(movement.id().value())
                    .bind::<SqlUuid, _>(item_id.value())
                    .bind::<SqlUuid, _>(warehouse_id.value())
                    .bind::<BigInt, _>(movement.sequence())
                    .bind::<BigInt, _>(movement.quantity_delta())
                    .bind::<BigInt, _>(movement.quantity_before())
                    .bind::<BigInt, _>(movement.quantity_after())
                    .bind::<Nullable<Text>, _>(
                        movement.reason_code().map(|value| value.as_str()),
                    )
                    .bind::<SqlUuid, _>(movement.idempotency_key())
                    .bind::<Nullable<Text>, _>(
                        movement.source().map(|value| value.source_type().as_str()),
                    )
                    .bind::<Nullable<SqlUuid>, _>(
                        movement.source().map(|value| value.source_id()),
                    )
                    .bind::<Timestamptz, _>(movement.recorded_at())
                    .execute(conn)
                    .await?;
                    Some(movement)
                } else {
                    None
                };

                let on_hand = movement
                    .as_ref()
                    .map_or(level.on_hand_quantity(), StockMovement::quantity_after);
                let sequence = movement
                    .as_ref()
                    .map_or(level.last_movement_sequence(), StockMovement::sequence);

                sql_query(
                    "UPDATE inventory_stock_levels SET on_hand_quantity=$3, reserved_quantity=$4, last_movement_sequence=$5, updated_at=$6 WHERE inventory_item_id=$1 AND warehouse_id=$2",
                )
                .bind::<SqlUuid, _>(item_id.value())
                .bind::<SqlUuid, _>(warehouse_id.value())
                .bind::<BigInt, _>(on_hand)
                .bind::<BigInt, _>(reserved)
                .bind::<BigInt, _>(sequence)
                .bind::<Timestamptz, _>(now)
                .execute(conn)
                .await?;

                update_reservation(conn, &reservation).await?;
                append_event(
                    conn,
                    reservation.id().value(),
                    transition.kind(),
                    transition.quantity(),
                    transition.remaining_quantity(),
                    command.idempotency_key,
                    now,
                )
                .await?;

                let updated = StockLevel::reconstitute(
                    item_id, warehouse_id, on_hand, reserved, sequence, now,
                )
                .map_err(map_domain_error)?;
                Ok(result(reservation, updated, movement, false))
            })
            .await;

        match tx {
            Ok(value) => Ok(value),
            Err(StockReservationRepositoryError::IdempotencyConflict) => {
                let mut conn = self.pool.get().await.map_err(pool_error)?;
                if let Some(event) = event_by_key(&mut conn, command.idempotency_key).await? {
                    let movement = movement_by_key(&mut conn, command.idempotency_key).await?;
                    if !event_matches_command(&event, movement.is_some(), &command, fulfill) {
                        return Err(StockReservationRepositoryError::IdempotencyConflict);
                    }
                    let reservation =
                        reservation_by_id(&mut conn, command.reservation_id.value(), false).await?;
                    let level = level_by_pair(&mut conn, item_id, warehouse_id, false).await?;
                    Ok(result(reservation, level, movement, true))
                } else {
                    Err(StockReservationRepositoryError::IdempotencyConflict)
                }
            }
            Err(error) => Err(error),
        }
    }
}

impl PostgresStockReservationRepository {
    async fn expire_one(
        &self,
        reservation_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<bool, StockReservationRepositoryError> {
        // Read the immutable scope first, then lock mutable rows in global order.
        let (item_id, warehouse_id) = {
            let mut connection = self.pool.get().await.map_err(pool_error)?;
            reservation_scope(&mut connection, reservation_id).await?
        };

        let mut connection = self.pool.get().await.map_err(pool_error)?;
        connection
            .transaction::<_, StockReservationRepositoryError, _>(async |connection| {
                // Expiration must remain possible after item retirement or warehouse deactivation.
                lock_item_and_warehouse(connection, item_id, warehouse_id, false).await?;
                let level = level_by_pair(connection, item_id, warehouse_id, true).await?;
                let mut reservation = reservation_by_id(connection, reservation_id, true).await?;

                if reservation.inventory_item_id() != item_id
                    || reservation.warehouse_id() != warehouse_id
                {
                    return Err(StockReservationRepositoryError::InvalidStoredData(
                        "Reservation stock scope changed".into(),
                    ));
                }

                if reservation.status() != StockReservationStatus::Active
                    || reservation
                        .expires_at()
                        .is_none_or(|expires_at| expires_at > now)
                {
                    return Ok(false);
                }

                let transition = reservation.expire(now).map_err(map_domain_error)?;
                let reserved_quantity = level
                    .reserved_quantity()
                    .checked_sub(transition.quantity())
                    .ok_or_else(|| {
                        StockReservationRepositoryError::InvalidStoredData(
                            "Reserved quantity underflow during reservation expiry".into(),
                        )
                    })?;

                sql_query(
                    "UPDATE inventory_stock_levels
                     SET reserved_quantity = $3, updated_at = $4
                     WHERE inventory_item_id = $1 AND warehouse_id = $2",
                )
                .bind::<SqlUuid, _>(item_id.value())
                .bind::<SqlUuid, _>(warehouse_id.value())
                .bind::<BigInt, _>(reserved_quantity)
                .bind::<Timestamptz, _>(now)
                .execute(connection)
                .await?;

                update_reservation(connection, &reservation).await?;
                append_event(
                    connection,
                    reservation.id().value(),
                    transition.kind(),
                    transition.quantity(),
                    transition.remaining_quantity(),
                    Uuid::new_v4(),
                    now,
                )
                .await?;

                Ok(true)
            })
            .await
    }
}
