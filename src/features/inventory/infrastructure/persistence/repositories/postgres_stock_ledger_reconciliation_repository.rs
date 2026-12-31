use async_trait::async_trait;
use diesel::{
    prelude::*,
    sql_query,
    sql_types::{BigInt, Nullable, Text, Uuid as SqlUuid},
};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use crate::{
    features::inventory::application::ports::{
        StockLedgerReconciliationIssue, StockLedgerReconciliationIssueCode,
        StockLedgerReconciliationPage, StockLedgerReconciliationRepository,
        StockLedgerReconciliationRepositoryError,
    },
    shared::{
        database::DbPool,
        pagination::{PaginatedResult, Pagination},
    },
};

#[derive(Clone)]
pub struct PostgresStockLedgerReconciliationRepository {
    pool: DbPool,
}

impl PostgresStockLedgerReconciliationRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[derive(QueryableByName)]
struct CountRow {
    #[diesel(sql_type = BigInt)]
    count: i64,
}

#[derive(QueryableByName)]
struct IssueRow {
    #[diesel(sql_type = SqlUuid)]
    inventory_item_id: Uuid,
    #[diesel(sql_type = SqlUuid)]
    warehouse_id: Uuid,
    #[diesel(sql_type = Text)]
    issue_code: String,
    #[diesel(sql_type = Nullable<BigInt>)]
    movement_sequence: Option<i64>,
    #[diesel(sql_type = Nullable<BigInt>)]
    projection_sequence: Option<i64>,
    #[diesel(sql_type = Nullable<BigInt>)]
    ledger_sequence: Option<i64>,
    #[diesel(sql_type = Nullable<BigInt>)]
    projection_on_hand: Option<i64>,
    #[diesel(sql_type = Nullable<BigInt>)]
    ledger_on_hand: Option<i64>,
}

fn pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> StockLedgerReconciliationRepositoryError {
    tracing::error!("Inventory reconciliation pool checkout failed: {error}");
    StockLedgerReconciliationRepositoryError::Storage(Box::new(error))
}

#[derive(Debug, thiserror::Error)]
enum ReconciliationTransactionError {
    #[error(transparent)]
    Diesel(#[from] diesel::result::Error),
    #[error(transparent)]
    Repository(#[from] StockLedgerReconciliationRepositoryError),
}

fn map_transaction_error(
    error: ReconciliationTransactionError,
) -> StockLedgerReconciliationRepositoryError {
    match error {
        ReconciliationTransactionError::Diesel(error) => {
            tracing::error!("Inventory stock ledger reconciliation query failed: {error}");
            StockLedgerReconciliationRepositoryError::Storage(Box::new(error))
        }
        ReconciliationTransactionError::Repository(error) => error,
    }
}

// Keep every anomaly definition in one CTE so the count and page queries
// share exactly the same checks inside one REPEATABLE READ snapshot.
const ANOMALIES_CTE: &str = r#"
WITH movement_chain AS (
    SELECT
        inventory_item_id,
        warehouse_id,
        sequence,
        quantity_before,
        quantity_after,
        LAG(sequence) OVER (
            PARTITION BY inventory_item_id, warehouse_id
            ORDER BY sequence
        ) AS previous_sequence,
        LAG(quantity_after) OVER (
            PARTITION BY inventory_item_id, warehouse_id
            ORDER BY sequence
        ) AS previous_quantity_after
    FROM inventory_stock_movements
),
latest_movements AS (
    SELECT DISTINCT ON (inventory_item_id, warehouse_id)
        inventory_item_id,
        warehouse_id,
        sequence,
        quantity_after
    FROM inventory_stock_movements
    ORDER BY inventory_item_id, warehouse_id, sequence DESC
),
anomalies AS (
    SELECT
        inventory_item_id,
        warehouse_id,
        'movement_sequence_gap'::text AS issue_code,
        sequence AS movement_sequence,
        NULL::bigint AS projection_sequence,
        sequence AS ledger_sequence,
        NULL::bigint AS projection_on_hand,
        quantity_after AS ledger_on_hand
    FROM movement_chain
    WHERE sequence <> COALESCE(previous_sequence + 1, 1)

    UNION ALL

    SELECT
        inventory_item_id,
        warehouse_id,
        'movement_balance_chain_mismatch'::text,
        sequence,
        NULL::bigint,
        sequence,
        NULL::bigint,
        quantity_after
    FROM movement_chain
    WHERE quantity_before <> COALESCE(previous_quantity_after, 0)

    UNION ALL

    SELECT
        levels.inventory_item_id,
        levels.warehouse_id,
        'projection_sequence_mismatch'::text,
        NULL::bigint,
        levels.last_movement_sequence,
        COALESCE(latest.sequence, 0),
        levels.on_hand_quantity,
        COALESCE(latest.quantity_after, 0)
    FROM inventory_stock_levels AS levels
    LEFT JOIN latest_movements AS latest
      ON latest.inventory_item_id = levels.inventory_item_id
     AND latest.warehouse_id = levels.warehouse_id
    WHERE levels.last_movement_sequence <> COALESCE(latest.sequence, 0)

    UNION ALL

    SELECT
        levels.inventory_item_id,
        levels.warehouse_id,
        'projection_quantity_mismatch'::text,
        NULL::bigint,
        levels.last_movement_sequence,
        COALESCE(latest.sequence, 0),
        levels.on_hand_quantity,
        COALESCE(latest.quantity_after, 0)
    FROM inventory_stock_levels AS levels
    LEFT JOIN latest_movements AS latest
      ON latest.inventory_item_id = levels.inventory_item_id
     AND latest.warehouse_id = levels.warehouse_id
    WHERE levels.on_hand_quantity <> COALESCE(latest.quantity_after, 0)

    UNION ALL

    SELECT
        movements.inventory_item_id,
        movements.warehouse_id,
        'movement_without_stock_level'::text,
        movements.sequence,
        NULL::bigint,
        movements.sequence,
        NULL::bigint,
        movements.quantity_after
    FROM inventory_stock_movements AS movements
    LEFT JOIN inventory_stock_levels AS levels
      ON levels.inventory_item_id = movements.inventory_item_id
     AND levels.warehouse_id = movements.warehouse_id
    WHERE levels.inventory_item_id IS NULL
)
"#;

#[async_trait]
impl StockLedgerReconciliationRepository for PostgresStockLedgerReconciliationRepository {
    async fn reconcile(
        &self,
        pagination: Pagination,
    ) -> Result<StockLedgerReconciliationPage, StockLedgerReconciliationRepositoryError> {
        let mut connection = self.pool.get().await.map_err(pool_error)?;
        let offset = i64::try_from(pagination.offset()).map_err(|_| {
            StockLedgerReconciliationRepositoryError::InvalidStoredData(
                "Reconciliation pagination offset is out of range".into(),
            )
        })?;
        let limit = i64::from(pagination.per_page());

        let result = connection
            .build_transaction()
            .repeatable_read()
            .read_only()
            .run::<_, ReconciliationTransactionError, _>(async |conn| {
                let stock_levels_checked =
                    sql_query("SELECT COUNT(*) AS count FROM inventory_stock_levels")
                        .get_result::<CountRow>(conn)
                        .await?
                        .count;
                let movements_checked =
                    sql_query("SELECT COUNT(*) AS count FROM inventory_stock_movements")
                        .get_result::<CountRow>(conn)
                        .await?
                        .count;
                let total = sql_query(format!(
                    "{ANOMALIES_CTE} SELECT COUNT(*) AS count FROM anomalies"
                ))
                .get_result::<CountRow>(conn)
                .await?
                .count;

                let stock_levels_checked = u64::try_from(stock_levels_checked).map_err(|_| {
                    StockLedgerReconciliationRepositoryError::InvalidStoredData(
                        "Invalid stock level count".into(),
                    )
                })?;
                let movements_checked = u64::try_from(movements_checked).map_err(|_| {
                    StockLedgerReconciliationRepositoryError::InvalidStoredData(
                        "Invalid movement count".into(),
                    )
                })?;
                let total = u64::try_from(total).map_err(|_| {
                    StockLedgerReconciliationRepositoryError::InvalidStoredData(
                        "Invalid reconciliation issue count".into(),
                    )
                })?;

                let rows = sql_query(format!(
                    "{ANOMALIES_CTE}
                    SELECT inventory_item_id, warehouse_id, issue_code, movement_sequence,
                           projection_sequence, ledger_sequence, projection_on_hand, ledger_on_hand
                    FROM anomalies
                    ORDER BY inventory_item_id, warehouse_id, issue_code,
                             movement_sequence NULLS FIRST
                    LIMIT $1 OFFSET $2"
                ))
                .bind::<BigInt, _>(limit)
                .bind::<BigInt, _>(offset)
                .load::<IssueRow>(conn)
                .await?;

                let issues = rows
                    .into_iter()
                    .map(|row| {
                        let code = StockLedgerReconciliationIssueCode::parse(&row.issue_code)
                            .ok_or_else(|| {
                                StockLedgerReconciliationRepositoryError::InvalidStoredData(
                                    format!(
                                        "Unknown reconciliation issue code: {}",
                                        row.issue_code
                                    ),
                                )
                            })?;
                        Ok(StockLedgerReconciliationIssue {
                            inventory_item_id: row.inventory_item_id,
                            warehouse_id: row.warehouse_id,
                            code,
                            movement_sequence: row.movement_sequence,
                            projection_sequence: row.projection_sequence,
                            ledger_sequence: row.ledger_sequence,
                            projection_on_hand: row.projection_on_hand,
                            ledger_on_hand: row.ledger_on_hand,
                        })
                    })
                    .collect::<Result<Vec<_>, StockLedgerReconciliationRepositoryError>>()?;

                Ok(StockLedgerReconciliationPage {
                    issues: PaginatedResult {
                        items: issues,
                        total,
                        page: pagination.page(),
                        per_page: pagination.per_page(),
                    },
                    stock_levels_checked,
                    movements_checked,
                })
            })
            .await;

        result.map_err(map_transaction_error)
    }
}
