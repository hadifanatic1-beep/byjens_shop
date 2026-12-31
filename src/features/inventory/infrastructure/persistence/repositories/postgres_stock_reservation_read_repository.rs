use async_trait::async_trait;
use chrono::{DateTime, Utc};
use diesel::{
    prelude::*,
    sql_query,
    sql_types::{BigInt, Nullable, Text, Timestamptz, Uuid as SqlUuid},
};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use crate::{
    features::inventory::{
        application::ports::{
            StockReservationEvent, StockReservationHistoryFilter, StockReservationReadRepository,
            StockReservationReadRepositoryError,
        },
        domain::{
            InventoryItemId, ReservationReferenceType, StockReservation, StockReservationId,
            StockReservationStatus, WarehouseId,
        },
    },
    shared::{database::DbPool, pagination::PaginatedResult},
};

#[derive(Clone)]
pub struct PostgresStockReservationReadRepository {
    pool: DbPool,
}

impl PostgresStockReservationReadRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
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
struct EventRow {
    #[diesel(sql_type = SqlUuid)]
    id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    reservation_id: Uuid,
    #[diesel(sql_type = BigInt)]
    sequence: i64,
    #[diesel(sql_type = Text)]
    event_type: String,
    #[diesel(sql_type = BigInt)]
    quantity: i64,
    #[diesel(sql_type = BigInt)]
    remaining_quantity: i64,
    #[diesel(sql_type = SqlUuid)]
    idempotency_key: Uuid,
    #[diesel(sql_type = Timestamptz)]
    occurred_at: DateTime<Utc>,
}

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = BigInt)]
    count: i64,
}

fn pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> StockReservationReadRepositoryError {
    StockReservationReadRepositoryError::Storage(Box::new(error))
}

fn map_reservation(
    row: ReservationRow,
) -> Result<StockReservation, StockReservationReadRepositoryError> {
    let reference_type = ReservationReferenceType::new(row.reference_type).map_err(|error| {
        StockReservationReadRepositoryError::InvalidStoredData(error.to_string())
    })?;
    let status = StockReservationStatus::parse(&row.status).ok_or_else(|| {
        StockReservationReadRepositoryError::InvalidStoredData("Unknown reservation status".into())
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
    .map_err(|error| StockReservationReadRepositoryError::InvalidStoredData(error.to_string()))
}

fn map_event(row: EventRow) -> StockReservationEvent {
    StockReservationEvent {
        id: row.id,
        reservation_id: StockReservationId::from_uuid(row.reservation_id),
        sequence: row.sequence,
        event_type: row.event_type,
        quantity: row.quantity,
        remaining_quantity: row.remaining_quantity,
        idempotency_key: row.idempotency_key,
        occurred_at: row.occurred_at,
    }
}

const RESERVATION_SELECT: &str = "SELECT id, inventory_item_id, warehouse_id, reference_type, reference_id, idempotency_key, quantity, fulfilled_quantity, released_quantity, expired_quantity, status, expires_at, created_at, updated_at FROM inventory_stock_reservations";

#[async_trait]
impl StockReservationReadRepository for PostgresStockReservationReadRepository {
    async fn find_by_id(
        &self,
        id: StockReservationId,
    ) -> Result<StockReservation, StockReservationReadRepositoryError> {
        let mut connection = self.pool.get().await.map_err(pool_error)?;
        let row = sql_query(format!("{RESERVATION_SELECT} WHERE id = $1"))
            .bind::<SqlUuid, _>(id.value())
            .get_result::<ReservationRow>(&mut connection)
            .await
            .optional()
            .map_err(|error| StockReservationReadRepositoryError::Storage(Box::new(error)))?
            .ok_or(StockReservationReadRepositoryError::ReservationNotFound)?;
        map_reservation(row)
    }

    async fn list(
        &self,
        filter: StockReservationHistoryFilter,
    ) -> Result<PaginatedResult<StockReservation>, StockReservationReadRepositoryError> {
        let mut connection = self.pool.get().await.map_err(pool_error)?;
        let pagination = filter.pagination;
        let item_id = filter.inventory_item_id.map(InventoryItemId::value);
        let warehouse_id = filter.warehouse_id.map(WarehouseId::value);
        let reference_type = filter
            .reference_type
            .as_ref()
            .map(ReservationReferenceType::as_str);
        let reference_id = filter.reference_id;
        let status = filter.status.map(StockReservationStatus::as_str);
        let expires_from = filter.expires_from;
        let expires_to = filter.expires_to;

        let total = sql_query(
            "SELECT COUNT(*) AS count FROM inventory_stock_reservations
             WHERE ($1::uuid IS NULL OR inventory_item_id = $1)
               AND ($2::uuid IS NULL OR warehouse_id = $2)
               AND ($3::varchar IS NULL OR reference_type = $3)
               AND ($4::uuid IS NULL OR reference_id = $4)
               AND ($5::varchar IS NULL OR status = $5)
               AND ($6::timestamptz IS NULL OR expires_at >= $6)
               AND ($7::timestamptz IS NULL OR expires_at <= $7)",
        )
        .bind::<Nullable<SqlUuid>, _>(item_id)
        .bind::<Nullable<SqlUuid>, _>(warehouse_id)
        .bind::<Nullable<Text>, _>(reference_type)
        .bind::<Nullable<SqlUuid>, _>(reference_id)
        .bind::<Nullable<Text>, _>(status)
        .bind::<Nullable<Timestamptz>, _>(expires_from)
        .bind::<Nullable<Timestamptz>, _>(expires_to)
        .get_result::<CountRow>(&mut connection)
        .await
        .map_err(|error| StockReservationReadRepositoryError::Storage(Box::new(error)))?
        .count;
        let total = u64::try_from(total).map_err(|_| {
            StockReservationReadRepositoryError::InvalidStoredData(
                "Invalid reservation count".into(),
            )
        })?;

        let rows = sql_query(
            "SELECT id, inventory_item_id, warehouse_id, reference_type, reference_id, idempotency_key,
                    quantity, fulfilled_quantity, released_quantity, expired_quantity, status,
                    expires_at, created_at, updated_at
             FROM inventory_stock_reservations
             WHERE ($1::uuid IS NULL OR inventory_item_id = $1)
               AND ($2::uuid IS NULL OR warehouse_id = $2)
               AND ($3::varchar IS NULL OR reference_type = $3)
               AND ($4::uuid IS NULL OR reference_id = $4)
               AND ($5::varchar IS NULL OR status = $5)
               AND ($6::timestamptz IS NULL OR expires_at >= $6)
               AND ($7::timestamptz IS NULL OR expires_at <= $7)
             ORDER BY created_at DESC, id DESC
             LIMIT $8 OFFSET $9",
        )
        .bind::<Nullable<SqlUuid>, _>(item_id)
        .bind::<Nullable<SqlUuid>, _>(warehouse_id)
        .bind::<Nullable<Text>, _>(reference_type)
        .bind::<Nullable<SqlUuid>, _>(reference_id)
        .bind::<Nullable<Text>, _>(status)
        .bind::<Nullable<Timestamptz>, _>(expires_from)
        .bind::<Nullable<Timestamptz>, _>(expires_to)
        .bind::<BigInt, _>(i64::from(pagination.per_page()))
        .bind::<BigInt, _>(pagination.offset() as i64)
        .load::<ReservationRow>(&mut connection)
        .await
        .map_err(|error| StockReservationReadRepositoryError::Storage(Box::new(error)))?;

        let items = rows
            .into_iter()
            .map(map_reservation)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PaginatedResult {
            items,
            total,
            page: pagination.page(),
            per_page: pagination.per_page(),
        })
    }

    async fn list_events(
        &self,
        reservation_id: StockReservationId,
        pagination: crate::shared::pagination::Pagination,
    ) -> Result<PaginatedResult<StockReservationEvent>, StockReservationReadRepositoryError> {
        let mut connection = self.pool.get().await.map_err(pool_error)?;
        let exists =
            sql_query("SELECT COUNT(*) AS count FROM inventory_stock_reservations WHERE id = $1")
                .bind::<SqlUuid, _>(reservation_id.value())
                .get_result::<CountRow>(&mut connection)
                .await
                .map_err(|error| StockReservationReadRepositoryError::Storage(Box::new(error)))?
                .count;
        if exists == 0 {
            return Err(StockReservationReadRepositoryError::ReservationNotFound);
        }

        let total = sql_query("SELECT COUNT(*) AS count FROM inventory_stock_reservation_events WHERE reservation_id = $1")
            .bind::<SqlUuid, _>(reservation_id.value())
            .get_result::<CountRow>(&mut connection)
            .await
            .map_err(|error| StockReservationReadRepositoryError::Storage(Box::new(error)))?
            .count;
        let total = u64::try_from(total).map_err(|_| {
            StockReservationReadRepositoryError::InvalidStoredData(
                "Invalid reservation event count".into(),
            )
        })?;

        let rows = sql_query(
            "SELECT id, reservation_id, sequence, event_type, quantity, remaining_quantity, idempotency_key, occurred_at
             FROM inventory_stock_reservation_events
             WHERE reservation_id = $1
             ORDER BY sequence ASC
             LIMIT $2 OFFSET $3",
        )
        .bind::<SqlUuid, _>(reservation_id.value())
        .bind::<BigInt, _>(i64::from(pagination.per_page()))
        .bind::<BigInt, _>(pagination.offset() as i64)
        .load::<EventRow>(&mut connection)
        .await
        .map_err(|error| StockReservationReadRepositoryError::Storage(Box::new(error)))?;

        Ok(PaginatedResult {
            items: rows.into_iter().map(map_event).collect(),
            total,
            page: pagination.page(),
            per_page: pagination.per_page(),
        })
    }
}
