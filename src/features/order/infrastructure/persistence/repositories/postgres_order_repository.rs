use async_trait::async_trait;
use diesel::{
    prelude::*,
    result::{DatabaseErrorKind, Error as DieselError},
    sql_query, sql_types,
};
use diesel_async::{AsyncConnection, RunQueryDsl};

use crate::{
    features::order::{
        application::ports::{OrderRepository, OrderRepositoryError},
        domain::{Order, OrderId},
        infrastructure::persistence::{
            mapping::map_order_rows,
            models::{NewOrderItemRow, NewOrderRow, OrderItemRow, OrderRow},
        },
    },
    schema::{order_items, orders},
    shared::database::DbPool,
};

#[derive(Debug, QueryableByName)]
struct ExpiredOrderIdRow {
    #[diesel(sql_type = sql_types::Uuid)]
    id: uuid::Uuid,
}

#[derive(Clone)]
pub struct PostgresOrderRepository {
    pool: DbPool,
}

impl PostgresOrderRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }

    async fn load_items(
        conn: &mut diesel_async::AsyncPgConnection,
        order_id: uuid::Uuid,
    ) -> Result<Vec<OrderItemRow>, OrderRepositoryError> {
        order_items::table
            .filter(order_items::order_id.eq(order_id))
            .order(order_items::id.asc())
            .select(OrderItemRow::as_select())
            .load(conn)
            .await
            .map_err(map_database_error)
    }

    async fn load_order(
        conn: &mut diesel_async::AsyncPgConnection,
        row: OrderRow,
    ) -> Result<Order, OrderRepositoryError> {
        let items = Self::load_items(conn, row.id).await?;
        map_order_rows(row, items).map_err(OrderRepositoryError::InvalidStoredData)
    }
}

fn map_database_error(error: DieselError) -> OrderRepositoryError {
    match error {
        DieselError::DatabaseError(DatabaseErrorKind::UniqueViolation, info) => {
            match info.constraint_name() {
                Some("uq_orders_number") => OrderRepositoryError::DuplicateOrderNumber,
                _ => {
                    tracing::error!(
                        constraint = ?info.constraint_name(),
                        "Unexpected Order unique constraint violation"
                    );
                    OrderRepositoryError::Storage(
                        "Unexpected Order unique constraint violation".into(),
                    )
                }
            }
        }
        other => {
            tracing::error!("Order database operation failed: {other}");
            OrderRepositoryError::Storage(Box::new(other))
        }
    }
}

fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> OrderRepositoryError {
    tracing::error!("Failed to get Order database connection: {error}");
    OrderRepositoryError::Storage(Box::new(error))
}

#[async_trait]
impl OrderRepository for PostgresOrderRepository {
    async fn insert(&self, order: Order) -> Result<Order, OrderRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let order_id = order.id().value();
        let buyer = order.buyer();
        let address = order.shipping_address();

        let order_row = NewOrderRow {
            id: order_id,
            number: order.number().as_str().to_owned(),
            buyer_user_id: order.buyer_id().value(),
            status: order.status().as_str().to_owned(),
            buyer_first_name: buyer.first_name().to_owned(),
            buyer_last_name: buyer.last_name().to_owned(),
            buyer_phone: buyer.phone().to_owned(),
            buyer_email: buyer.email().map(str::to_owned),
            recipient_name: address.recipient().to_owned(),
            recipient_phone: address.phone().to_owned(),
            shipping_country: address.country().to_owned(),
            shipping_region: address.region().map(str::to_owned),
            shipping_city: address.city().to_owned(),
            shipping_postal_code: address.postal_code().map(str::to_owned),
            shipping_address_line_1: address.address_line_1().to_owned(),
            shipping_address_line_2: address.address_line_2().map(str::to_owned),
            shipping_latitude_e7: address.latitude_e7(),
            shipping_longitude_e7: address.longitude_e7(),
            currency: order.currency().as_str().to_owned(),
            subtotal_minor: order.subtotal_minor(),
            total_minor: order.total_minor(),
            total_quantity: order.total_quantity(),
            reservation_expires_at: order.reservation_expires_at(),
            created_at: order.created_at(),
            updated_at: order.updated_at(),
        };

        let item_rows: Vec<NewOrderItemRow> = order
            .items()
            .iter()
            .map(|item| NewOrderItemRow {
                id: item.id().value(),
                order_id,
                product_id: item.product_id().value(),
                variant_id: item.variant_id().map(|id| id.value()),
                sku_snapshot: item.sku_snapshot().map(str::to_owned),
                title_snapshot: item.title_snapshot().to_owned(),
                quantity: item.quantity(),
                fulfilled_quantity: item.fulfilled_quantity(),
                unit_price_minor: item.unit_price().amount_minor(),
                line_total_minor: item.line_total().amount_minor(),
            })
            .collect();

        conn.transaction::<_, DieselError, _>(async |conn| {
            diesel::insert_into(orders::table)
                .values(&order_row)
                .execute(conn)
                .await?;

            diesel::insert_into(order_items::table)
                .values(&item_rows)
                .execute(conn)
                .await?;

            Ok(())
        })
        .await
        .map_err(map_database_error)?;

        Ok(order)
    }

    async fn insert_with_reservation(
        &self,
        order: Order,
        warehouse_code: &str,
    ) -> Result<Order, OrderRepositoryError> {
        let reservation_expires_at = order.reservation_expires_at().ok_or_else(|| {
            OrderRepositoryError::InvalidStoredData(
                "A reservable checkout order must have a reservation expiry".to_owned(),
            )
        })?;
        if order.status().as_str() != "pending_payment" {
            return Err(OrderRepositoryError::InvalidStoredData(
                "Only pending-payment orders can initialize inventory reservations".to_owned(),
            ));
        }
        if warehouse_code.trim().is_empty() || warehouse_code.trim() != warehouse_code {
            return Err(OrderRepositoryError::InvalidStoredData(
                "Reservation warehouse code must be non-empty and trimmed".to_owned(),
            ));
        }

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let order_id = order.id().value();
        let buyer = order.buyer();
        let address = order.shipping_address();

        let order_row = NewOrderRow {
            id: order_id,
            number: order.number().as_str().to_owned(),
            buyer_user_id: order.buyer_id().value(),
            status: order.status().as_str().to_owned(),
            buyer_first_name: buyer.first_name().to_owned(),
            buyer_last_name: buyer.last_name().to_owned(),
            buyer_phone: buyer.phone().to_owned(),
            buyer_email: buyer.email().map(str::to_owned),
            recipient_name: address.recipient().to_owned(),
            recipient_phone: address.phone().to_owned(),
            shipping_country: address.country().to_owned(),
            shipping_region: address.region().map(str::to_owned),
            shipping_city: address.city().to_owned(),
            shipping_postal_code: address.postal_code().map(str::to_owned),
            shipping_address_line_1: address.address_line_1().to_owned(),
            shipping_address_line_2: address.address_line_2().map(str::to_owned),
            shipping_latitude_e7: address.latitude_e7(),
            shipping_longitude_e7: address.longitude_e7(),
            currency: order.currency().as_str().to_owned(),
            subtotal_minor: order.subtotal_minor(),
            total_minor: order.total_minor(),
            total_quantity: order.total_quantity(),
            reservation_expires_at: Some(reservation_expires_at),
            created_at: order.created_at(),
            updated_at: order.updated_at(),
        };

        let item_rows: Vec<NewOrderItemRow> = order
            .items()
            .iter()
            .map(|item| NewOrderItemRow {
                id: item.id().value(),
                order_id,
                product_id: item.product_id().value(),
                variant_id: item.variant_id().map(|id| id.value()),
                sku_snapshot: item.sku_snapshot().map(str::to_owned),
                title_snapshot: item.title_snapshot().to_owned(),
                quantity: item.quantity(),
                fulfilled_quantity: item.fulfilled_quantity(),
                unit_price_minor: item.unit_price().amount_minor(),
                line_total_minor: item.line_total().amount_minor(),
            })
            .collect();

        conn.transaction::<_, DieselError, _>(async |conn| {
            diesel::insert_into(orders::table)
                .values(&order_row)
                .execute(conn)
                .await?;

            diesel::insert_into(order_items::table)
                .values(&item_rows)
                .execute(conn)
                .await?;

            sql_query(
                "INSERT INTO order_reservation_attempts (
                    order_id, warehouse_code, reservation_expires_at
                 ) VALUES ($1, $2, $3)",
            )
            .bind::<sql_types::Uuid, _>(order_id)
            .bind::<sql_types::Varchar, _>(warehouse_code)
            .bind::<sql_types::Timestamptz, _>(reservation_expires_at)
            .execute(conn)
            .await?;

            for item in order.items() {
                sql_query(
                    "INSERT INTO order_item_reservations (
                        order_item_id, order_id, idempotency_key,
                        release_idempotency_key, quantity, status
                     ) VALUES ($1, $2, $3, $4, $5, 'pending')",
                )
                .bind::<sql_types::Uuid, _>(item.id().value())
                .bind::<sql_types::Uuid, _>(order_id)
                .bind::<sql_types::Uuid, _>(uuid::Uuid::new_v4())
                .bind::<sql_types::Uuid, _>(uuid::Uuid::new_v4())
                .bind::<sql_types::BigInt, _>(item.quantity())
                .execute(conn)
                .await?;
            }

            Ok(())
        })
        .await
        .map_err(map_database_error)?;

        Ok(order)
    }

    async fn find_by_id(
        &self,
        id: crate::features::order::domain::OrderId,
    ) -> Result<Option<Order>, OrderRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = orders::table
            .find(id.value())
            .select(OrderRow::as_select())
            .first(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?;

        match row {
            Some(row) => Self::load_order(&mut conn, row).await.map(Some),
            None => Ok(None),
        }
    }

    async fn find_by_number(
        &self,
        number: &crate::features::order::domain::OrderNumber,
    ) -> Result<Option<Order>, OrderRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let row = orders::table
            .filter(orders::number.eq(number.as_str()))
            .select(OrderRow::as_select())
            .first(&mut conn)
            .await
            .optional()
            .map_err(map_database_error)?;

        match row {
            Some(row) => Self::load_order(&mut conn, row).await.map(Some),
            None => Ok(None),
        }
    }

    async fn expire_due_orders(
        &self,
        now: chrono::DateTime<chrono::Utc>,
        limit: i64,
    ) -> Result<Vec<OrderId>, OrderRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let rows = sql_query(
            "WITH due_orders AS (
                 SELECT id
                 FROM orders
                 WHERE status = 'pending_payment'
                   AND reservation_expires_at IS NOT NULL
                   AND reservation_expires_at <= $1
                 ORDER BY reservation_expires_at, id
                 FOR UPDATE SKIP LOCKED
                 LIMIT $2
             ),
             expired_orders AS (
                 UPDATE orders
                 SET status = 'expired',
                     updated_at = GREATEST(orders.updated_at, $1)
                 FROM due_orders
                 WHERE orders.id = due_orders.id
                   AND orders.status = 'pending_payment'
                 RETURNING orders.id
             ),
             released_lines AS (
                 UPDATE order_item_reservations
                 SET status = 'released',
                     last_error = 'Order reservation deadline has passed',
                     updated_at = GREATEST(updated_at, $1)
                 WHERE order_id IN (SELECT id FROM expired_orders)
                   AND status = 'reserved'
                 RETURNING order_id
             ),
             failed_attempts AS (
                 UPDATE order_reservation_attempts
                 SET status = 'failed',
                     claim_token = NULL,
                     claimed_until = NULL,
                     last_error = 'Order reservation deadline has passed',
                     updated_at = GREATEST(updated_at, $1)
                 WHERE order_id IN (SELECT id FROM expired_orders)
                   AND status = 'reserved'
                 RETURNING order_id
             )
             SELECT id FROM expired_orders",
        )
        .bind::<sql_types::Timestamptz, _>(now)
        .bind::<sql_types::BigInt, _>(limit)
        .load::<ExpiredOrderIdRow>(&mut conn)
        .await
        .map_err(map_database_error)?;

        Ok(rows
            .into_iter()
            .map(|row| OrderId::from_uuid(row.id))
            .collect())
    }
}
