use async_trait::async_trait;
use diesel::{
    prelude::*,
    result::{DatabaseErrorKind, Error as DieselError},
    sql_query,
    sql_types::{SmallInt, Text, Timestamptz, Uuid as SqlUuid},
};
use diesel_async::{AsyncConnection, RunQueryDsl};

use crate::{
    features::inventory::{
        application::ports::{InventoryRepository, InventoryRepositoryError},
        domain::{InventoryItem, InventoryItemId, StockLevel, Warehouse, WarehouseId},
        infrastructure::persistence::mapping::{
            map_inventory_item_row, map_stock_level_row, map_warehouse_row,
        },
    },
    integrations::sellable_item::{SellableItemLifecycleEvent, SellableItemTransition},
    schema::{inventory_items, inventory_lifecycle_inbox, inventory_stock_levels, warehouses},
    shared::database::DbPool,
};

#[derive(Clone)]
pub struct PostgresInventoryRepository {
    pool: DbPool,
}

impl PostgresInventoryRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

fn map_database_error(error: DieselError) -> InventoryRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_warehouses_code") => InventoryRepositoryError::DuplicateWarehouseCode,
                Some("uq_inventory_items_sellable_item") => {
                    InventoryRepositoryError::SellableItemAlreadyRegistered
                }
                _ => {
                    tracing::error!(
                        constraint = ?info.constraint_name(),
                        "Unexpected Inventory unique constraint violation"
                    );
                    InventoryRepositoryError::Storage(
                        "Unexpected unique constraint violation".into(),
                    )
                }
            }
        }
        DieselError::DatabaseError(
            DatabaseErrorKind::ForeignKeyViolation | DatabaseErrorKind::RestrictViolation,
            info,
        ) => {
            tracing::error!(
                constraint = ?info.constraint_name(),
                "Unexpected Inventory foreign key violation"
            );
            InventoryRepositoryError::Storage("Unexpected foreign key constraint violation".into())
        }
        other => {
            tracing::error!("Inventory database operation failed: {other}");
            InventoryRepositoryError::Storage(Box::new(other))
        }
    }
}

fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> InventoryRepositoryError {
    tracing::error!("Failed to get Inventory database connection: {error}");
    InventoryRepositoryError::Storage(Box::new(error))
}

#[async_trait]
impl InventoryRepository for PostgresInventoryRepository {
    async fn insert_warehouse(
        &self,
        warehouse: Warehouse,
    ) -> Result<Warehouse, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = diesel::insert_into(warehouses::table)
            .values((
                warehouses::id.eq(warehouse.id().value()),
                warehouses::code.eq(warehouse.code().as_str()),
                warehouses::name.eq(warehouse.name().as_str()),
                warehouses::status.eq(warehouse.status().as_str()),
                warehouses::created_at.eq(warehouse.created_at()),
                warehouses::updated_at.eq(warehouse.updated_at()),
            ))
            .returning(crate::features::inventory::infrastructure::persistence::models::WarehouseRow::as_returning())
            .get_result(&mut conn)
            .await
            .map_err(map_database_error)?;
        map_warehouse_row(row)
    }

    async fn find_warehouse(
        &self,
        id: WarehouseId,
    ) -> Result<Option<Warehouse>, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = warehouses::table
            .find(id.value())
            .select(crate::features::inventory::infrastructure::persistence::models::WarehouseRow::as_select())
            .first(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?;
        row.map(map_warehouse_row).transpose()
    }

    async fn find_warehouse_by_code(
        &self,
        code: &str,
    ) -> Result<Option<Warehouse>, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = warehouses::table
            .filter(warehouses::code.eq(code))
            .select(crate::features::inventory::infrastructure::persistence::models::WarehouseRow::as_select())
            .first(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?;
        row.map(map_warehouse_row).transpose()
    }

    async fn update_warehouse(
        &self,
        warehouse: Warehouse,
    ) -> Result<Warehouse, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = diesel::update(warehouses::table.find(warehouse.id().value()))
            .set((
                warehouses::name.eq(warehouse.name().as_str()),
                warehouses::status.eq(warehouse.status().as_str()),
                warehouses::updated_at.eq(warehouse.updated_at()),
            ))
            .returning(crate::features::inventory::infrastructure::persistence::models::WarehouseRow::as_returning())
            .get_result(&mut conn)
            .await
            .map_err(|error| match error {
                DieselError::NotFound => InventoryRepositoryError::WarehouseNotFound,
                other => map_database_error(other),
            })?;
        map_warehouse_row(row)
    }

    async fn register_inventory_item(
        &self,
        item: InventoryItem,
    ) -> Result<InventoryItem, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = diesel::insert_into(inventory_items::table)
            .values((
                inventory_items::id.eq(item.id().value()),
                inventory_items::sellable_item_id.eq(item.sellable_item().value()),
                inventory_items::created_at.eq(item.created_at()),
            ))
            .returning(crate::features::inventory::infrastructure::persistence::models::InventoryItemRow::as_returning())
            .get_result(&mut conn)
            .await
            .map_err(map_database_error)?;
        map_inventory_item_row(row)
    }

    async fn find_inventory_item(
        &self,
        id: InventoryItemId,
    ) -> Result<Option<InventoryItem>, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = inventory_items::table
            .find(id.value())
            .select(crate::features::inventory::infrastructure::persistence::models::InventoryItemRow::as_select())
            .first(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?;
        row.map(map_inventory_item_row).transpose()
    }

    async fn find_inventory_item_by_sellable_item(
        &self,
        reference: crate::integrations::sellable_item::SellableItemReference,
    ) -> Result<Option<InventoryItem>, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = inventory_items::table
            .filter(inventory_items::sellable_item_id.eq(reference.value()))
            .select(crate::features::inventory::infrastructure::persistence::models::InventoryItemRow::as_select())
            .first(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?;
        row.map(map_inventory_item_row).transpose()
    }

    async fn apply_lifecycle_event(
        &self,
        event: SellableItemLifecycleEvent,
    ) -> Result<(), InventoryRepositoryError> {
        if event.schema_version != 1 {
            return Err(InventoryRepositoryError::InvalidStoredData(
                "Unsupported sellable-item lifecycle schema version".to_owned(),
            ));
        }

        let (status, event_type) = match (event.revision, event.transition) {
            (1, SellableItemTransition::Registered) => {
                ("active", "sellable_item.registered")
            }
            (2, SellableItemTransition::Retired) => ("retired", "sellable_item.retired"),
            _ => {
                return Err(InventoryRepositoryError::InvalidStoredData(
                    "Unsupported sellable-item lifecycle revision/transition".to_owned(),
                ));
            }
        };

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let result = conn
            .transaction::<_, DieselError, _>(async |conn| {
                let received = diesel::insert_into(inventory_lifecycle_inbox::table)
                    .values((
                        inventory_lifecycle_inbox::event_id.eq(event.event_id),
                        inventory_lifecycle_inbox::subject_id.eq(event.reference.value()),
                        inventory_lifecycle_inbox::subject_revision.eq(i16::from(event.revision)),
                        inventory_lifecycle_inbox::event_type.eq(event_type),
                    ))
                    .on_conflict_do_nothing()
                    .returning(inventory_lifecycle_inbox::event_id)
                    .get_result::<uuid::Uuid>(conn)
                    .await
                    .optional()?;

                // A previously committed inbox row means this exact event
                // has already been applied (the inbox and state share a tx).
                if received.is_none() {
                    return Ok(());
                }

                sql_query(
                    r#"
                    INSERT INTO inventory_items
                        (id, sellable_item_id, created_at, status, lifecycle_revision)
                    VALUES ($1, $2, $3, $4, $5)
                    ON CONFLICT (sellable_item_id) DO UPDATE
                    SET status = EXCLUDED.status,
                        lifecycle_revision = EXCLUDED.lifecycle_revision
                    WHERE inventory_items.lifecycle_revision < EXCLUDED.lifecycle_revision
                    "#,
                )
                .bind::<SqlUuid, _>(uuid::Uuid::new_v4())
                .bind::<SqlUuid, _>(event.reference.value())
                .bind::<Timestamptz, _>(event.occurred_at)
                .bind::<Text, _>(status)
                .bind::<SmallInt, _>(i16::from(event.revision))
                .execute(conn)
                .await?;
                Ok(())
            })
            .await;

        result.map_err(map_database_error)
    }

    async fn reconcile_lifecycle_event(
        &self,
        event: SellableItemLifecycleEvent,
    ) -> Result<(), InventoryRepositoryError> {
        if event.schema_version != 1 {
            return Err(InventoryRepositoryError::InvalidStoredData(
                "Unsupported sellable-item lifecycle schema version".to_owned(),
            ));
        }

        let status = match (event.revision, event.transition) {
            (1, SellableItemTransition::Registered) => "active",
            (2, SellableItemTransition::Retired) => "retired",
            _ => {
                return Err(InventoryRepositoryError::InvalidStoredData(
                    "Unsupported sellable-item lifecycle revision/transition".to_owned(),
                ));
            }
        };

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let result = conn
            .transaction::<_, DieselError, _>(async |conn| {
                sql_query(
                    r#"
                    INSERT INTO inventory_items
                        (id, sellable_item_id, created_at, status, lifecycle_revision)
                    VALUES ($1, $2, $3, $4, $5)
                    ON CONFLICT (sellable_item_id) DO UPDATE
                    SET status = EXCLUDED.status,
                        lifecycle_revision = EXCLUDED.lifecycle_revision
                    WHERE inventory_items.lifecycle_revision < EXCLUDED.lifecycle_revision
                    "#,
                )
                .bind::<SqlUuid, _>(uuid::Uuid::new_v4())
                .bind::<SqlUuid, _>(event.reference.value())
                .bind::<Timestamptz, _>(event.occurred_at)
                .bind::<Text, _>(status)
                .bind::<SmallInt, _>(i16::from(event.revision))
                .execute(conn)
                .await?;
                Ok(())
            })
            .await;

        result.map_err(map_database_error)
    }

    async fn find_stock_level(
        &self,
        inventory_item_id: InventoryItemId,
        warehouse_id: WarehouseId,
    ) -> Result<Option<StockLevel>, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = inventory_stock_levels::table
            .filter(inventory_stock_levels::inventory_item_id.eq(inventory_item_id.value()))
            .filter(inventory_stock_levels::warehouse_id.eq(warehouse_id.value()))
            .select(crate::features::inventory::infrastructure::persistence::models::StockLevelRow::as_select())
            .first(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?;
        row.map(map_stock_level_row).transpose()
    }

    async fn list_stock_levels_for_item(
        &self,
        inventory_item_id: InventoryItemId,
    ) -> Result<Vec<StockLevel>, InventoryRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let rows = inventory_stock_levels::table
            .filter(inventory_stock_levels::inventory_item_id.eq(inventory_item_id.value()))
            .order(inventory_stock_levels::warehouse_id.asc())
            .select(crate::features::inventory::infrastructure::persistence::models::StockLevelRow::as_select())
            .load(&mut conn)
            .await
            .map_err(map_database_error)?;
        rows.into_iter().map(map_stock_level_row).collect()
    }
}
