use async_trait::async_trait;
use chrono::{DateTime, Utc};
use diesel::{
    prelude::*,
    sql_query,
    sql_types::{BigInt, Bool, Nullable, Text, Timestamptz, Uuid as SqlUuid},
};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use crate::{
    features::inventory::{
        application::ports::{
            StockMovementHistoryFilter, StockMovementReadRepository,
            StockMovementReadRepositoryError,
        },
        domain::{
            InventoryItemId, MovementReasonCode, MovementSource, MovementSourceType, StockMovement,
            StockMovementId, StockMovementType, WarehouseId,
        },
    },
    shared::{database::DbPool, pagination::PaginatedResult},
};

#[derive(Clone)]
pub struct PostgresStockMovementReadRepository {
    pool: DbPool,
}

impl PostgresStockMovementReadRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[derive(QueryableByName)]
struct ExistsRow {
    #[diesel(sql_type = Bool)]
    found: bool,
}

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = BigInt)]
    count: i64,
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
) -> StockMovementReadRepositoryError {
    tracing::error!("Inventory movement read pool checkout failed: {error}");
    StockMovementReadRepositoryError::Storage(Box::new(error))
}

fn map_movement(row: MovementRow) -> Result<StockMovement, StockMovementReadRepositoryError> {
    let movement_type = StockMovementType::parse(&row.movement_type).ok_or_else(|| {
        StockMovementReadRepositoryError::InvalidStoredData("Unknown movement type".into())
    })?;
    let reason_code = row
        .reason_code
        .map(MovementReasonCode::new)
        .transpose()
        .map_err(|error| StockMovementReadRepositoryError::InvalidStoredData(error.to_string()))?;
    let source = match (row.source_type, row.source_id) {
        (None, None) => None,
        (Some(source_type), Some(source_id)) => Some(MovementSource::new(
            MovementSourceType::new(source_type).map_err(|error| {
                StockMovementReadRepositoryError::InvalidStoredData(error.to_string())
            })?,
            source_id,
        )),
        _ => {
            return Err(StockMovementReadRepositoryError::InvalidStoredData(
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
    .map_err(|error| StockMovementReadRepositoryError::InvalidStoredData(error.to_string()))
}

#[derive(Debug, thiserror::Error)]
enum ReadTransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),
    #[error(transparent)]
    Repository(#[from] StockMovementReadRepositoryError),
}

fn map_transaction_error(error: ReadTransactionError) -> StockMovementReadRepositoryError {
    match error {
        ReadTransactionError::Diesel(error) => {
            tracing::error!("Inventory movement history query failed: {error}");
            StockMovementReadRepositoryError::Storage(Box::new(error))
        }
        ReadTransactionError::Repository(error) => error,
    }
}

#[async_trait]
impl StockMovementReadRepository for PostgresStockMovementReadRepository {
    async fn find_by_id(
        &self,
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
        movement_id: StockMovementId,
    ) -> Result<StockMovement, StockMovementReadRepositoryError> {
        let mut connection = self.pool.get().await.map_err(pool_error)?;
        let row = sql_query(
            r#"
            SELECT id, inventory_item_id, warehouse_id, sequence, movement_type,
                   quantity_delta, quantity_before, quantity_after, reason_code,
                   idempotency_key, source_type, source_id, recorded_at
            FROM inventory_stock_movements
            WHERE id = $1
              AND inventory_item_id = $2
              AND warehouse_id = $3
            "#,
        )
        .bind::<SqlUuid, _>(movement_id.value())
        .bind::<SqlUuid, _>(inventory_item_id.value())
        .bind::<SqlUuid, _>(warehouse_id.value())
        .get_result::<MovementRow>(&mut connection)
        .await
        .optional()
        .map_err(|error| {
            tracing::error!("Inventory stock movement detail query failed: {error}");
            StockMovementReadRepositoryError::Storage(Box::new(error))
        })?;

        row.map(map_movement)
            .transpose()?
            .ok_or(StockMovementReadRepositoryError::StockMovementNotFound)
    }

    async fn list_history(
        &self,
        filter: StockMovementHistoryFilter,
    ) -> Result<PaginatedResult<StockMovement>, StockMovementReadRepositoryError> {
        let mut connection = self.pool.get().await.map_err(pool_error)?;
        let pagination = filter.pagination;

        let result = connection
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, ReadTransactionError, _>(async |conn| {
                let item_exists = sql_query(
                    "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE id = $1) AS found",
                )
                .bind::<SqlUuid, _>(filter.inventory_item_id.value())
                .get_result::<ExistsRow>(conn)
                .await?
                .found;
                if !item_exists {
                    return Err(StockMovementReadRepositoryError::InventoryItemNotFound.into());
                }

                let warehouse_exists =
                    sql_query("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = $1) AS found")
                        .bind::<SqlUuid, _>(filter.warehouse_id.value())
                        .get_result::<ExistsRow>(conn)
                        .await?
                        .found;
                if !warehouse_exists {
                    return Err(StockMovementReadRepositoryError::WarehouseNotFound.into());
                }

                let total = sql_query(
                    r#"
                    SELECT COUNT(*) AS count
                    FROM inventory_stock_movements
                    WHERE inventory_item_id = $1
                      AND warehouse_id = $2
                      AND ($3::varchar IS NULL OR movement_type = $3)
                      AND ($4::timestamptz IS NULL OR recorded_at >= $4)
                      AND ($5::timestamptz IS NULL OR recorded_at <= $5)
                      AND ($6::varchar IS NULL OR source_type = $6)
                      AND ($7::uuid IS NULL OR source_id = $7)
                    "#,
                )
                .bind::<SqlUuid, _>(filter.inventory_item_id.value())
                .bind::<SqlUuid, _>(filter.warehouse_id.value())
                .bind::<Nullable<Text>, _>(filter.movement_type.map(StockMovementType::as_str))
                .bind::<Nullable<Timestamptz>, _>(filter.recorded_from)
                .bind::<Nullable<Timestamptz>, _>(filter.recorded_to)
                .bind::<Nullable<Text>, _>(filter.source_type.as_ref().map(|value| value.as_str()))
                .bind::<Nullable<SqlUuid>, _>(filter.source_id)
                .get_result::<CountRow>(conn)
                .await?
                .count;
                let total = u64::try_from(total).map_err(|_| {
                    StockMovementReadRepositoryError::InvalidStoredData(
                        "Invalid movement history count".into(),
                    )
                })?;

                let rows = sql_query(
                    r#"
                    SELECT id, inventory_item_id, warehouse_id, sequence, movement_type,
                           quantity_delta, quantity_before, quantity_after, reason_code,
                           idempotency_key, source_type, source_id, recorded_at
                    FROM inventory_stock_movements
                    WHERE inventory_item_id = $1
                      AND warehouse_id = $2
                      AND ($3::varchar IS NULL OR movement_type = $3)
                      AND ($4::timestamptz IS NULL OR recorded_at >= $4)
                      AND ($5::timestamptz IS NULL OR recorded_at <= $5)
                      AND ($6::varchar IS NULL OR source_type = $6)
                      AND ($7::uuid IS NULL OR source_id = $7)
                    ORDER BY sequence ASC
                    LIMIT $8 OFFSET $9
                    "#,
                )
                .bind::<SqlUuid, _>(filter.inventory_item_id.value())
                .bind::<SqlUuid, _>(filter.warehouse_id.value())
                .bind::<Nullable<Text>, _>(filter.movement_type.map(StockMovementType::as_str))
                .bind::<Nullable<Timestamptz>, _>(filter.recorded_from)
                .bind::<Nullable<Timestamptz>, _>(filter.recorded_to)
                .bind::<Nullable<Text>, _>(filter.source_type.as_ref().map(|value| value.as_str()))
                .bind::<Nullable<SqlUuid>, _>(filter.source_id)
                .bind::<BigInt, _>(i64::from(pagination.per_page()))
                .bind::<BigInt, _>(pagination.offset() as i64)
                .load::<MovementRow>(conn)
                .await?;

                let items = rows
                    .into_iter()
                    .map(map_movement)
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(PaginatedResult {
                    items,
                    total,
                    page: pagination.page(),
                    per_page: pagination.per_page(),
                })
            })
            .await;

        result.map_err(map_transaction_error)
    }
}
