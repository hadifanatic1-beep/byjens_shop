use async_trait::async_trait;
use chrono::{DateTime, Utc};
use diesel::{prelude::*, sql_query};
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::delivery::{
        application::ports::{DeliveryAddressRepository, DeliveryAddressRepositoryError},
        domain::DeliveryAddress,
        infrastructure::persistence::{
            mapping::{map_address_diesel_error, map_address_pool_error, map_address_row},
            models::{DeliveryAddressRow, NewDeliveryAddressRow},
        },
    },
    schema::delivery_addresses,
    shared::database::DbPool,
};

pub struct PostgresDeliveryAddressRepository {
    pool: DbPool,
}

impl PostgresDeliveryAddressRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl DeliveryAddressRepository for PostgresDeliveryAddressRepository {
    async fn insert(&self, address: DeliveryAddress) -> Result<(), DeliveryAddressRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_address_pool_error)?;
        conn.transaction::<(), TransactionError, _>(async |conn| {
            if address.is_default() {
                lock_owner(conn, address.owner_user_id()).await?;
                clear_default(conn, address.owner_user_id()).await?;
            }

            let row = NewDeliveryAddressRow::from(&address);
            diesel::insert_into(delivery_addresses::table)
                .values(&row)
                .execute(conn)
                .await?;
            Ok(())
        })
        .await
        .map_err(map_transaction_error)
    }

    async fn list_by_owner(
        &self,
        owner_user_id: Uuid,
    ) -> Result<Vec<DeliveryAddress>, DeliveryAddressRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_address_pool_error)?;
        let rows = delivery_addresses::table
            .filter(delivery_addresses::owner_user_id.eq(owner_user_id))
            .order((
                delivery_addresses::is_default.desc(),
                delivery_addresses::created_at.desc(),
                delivery_addresses::id.desc(),
            ))
            .select(DeliveryAddressRow::as_select())
            .load::<DeliveryAddressRow>(&mut conn)
            .await
            .map_err(map_address_diesel_error)?;
        rows.into_iter().map(map_address_row).collect()
    }

    async fn find_by_id(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
    ) -> Result<Option<DeliveryAddress>, DeliveryAddressRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_address_pool_error)?;
        let row = delivery_addresses::table
            .filter(delivery_addresses::owner_user_id.eq(owner_user_id))
            .filter(delivery_addresses::id.eq(address_id))
            .select(DeliveryAddressRow::as_select())
            .first::<DeliveryAddressRow>(&mut conn)
            .await
            .optional()
            .map_err(map_address_diesel_error)?;
        row.map(map_address_row).transpose()
    }

    async fn replace(
        &self,
        address: DeliveryAddress,
        expected_updated_at: DateTime<Utc>,
    ) -> Result<DeliveryAddress, DeliveryAddressRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_address_pool_error)?;
        conn.transaction::<DeliveryAddress, TransactionError, _>(async |conn| {
            lock_owner(conn, address.owner_user_id()).await?;
            let existing = delivery_addresses::table
                .filter(delivery_addresses::owner_user_id.eq(address.owner_user_id()))
                .filter(delivery_addresses::id.eq(address.id()))
                .for_update()
                .select(DeliveryAddressRow::as_select())
                .first::<DeliveryAddressRow>(conn)
                .await
                .optional()?
                .ok_or(DeliveryAddressRepositoryError::NotFound)?;

            if existing.updated_at != expected_updated_at {
                return Err(DeliveryAddressRepositoryError::Conflict.into());
            }

            if address.is_default() {
                clear_default(conn, address.owner_user_id()).await?;
            }

            let updated_at = std::cmp::max(
                address.updated_at(),
                existing.updated_at + chrono::Duration::microseconds(1),
            );
            diesel::update(
                delivery_addresses::table
                    .filter(delivery_addresses::owner_user_id.eq(address.owner_user_id()))
                    .filter(delivery_addresses::id.eq(address.id())),
            )
            .set((
                delivery_addresses::label.eq(address.label().map(str::to_owned)),
                delivery_addresses::recipient_name.eq(address.recipient_name().to_owned()),
                delivery_addresses::recipient_phone.eq(address.recipient_phone().to_owned()),
                delivery_addresses::country_code.eq(address.country_code().to_owned()),
                delivery_addresses::region.eq(address.region().map(str::to_owned)),
                delivery_addresses::city.eq(address.city().to_owned()),
                delivery_addresses::postal_code.eq(address.postal_code().map(str::to_owned)),
                delivery_addresses::address_line_1.eq(address.address_line_1().to_owned()),
                delivery_addresses::address_line_2.eq(address.address_line_2().map(str::to_owned)),
                delivery_addresses::latitude_e7.eq(address.latitude_e7()),
                delivery_addresses::longitude_e7.eq(address.longitude_e7()),
                delivery_addresses::is_default.eq(address.is_default()),
                delivery_addresses::updated_at.eq(updated_at),
            ))
            .execute(conn)
            .await?;

            let updated = delivery_addresses::table
                .filter(delivery_addresses::owner_user_id.eq(address.owner_user_id()))
                .filter(delivery_addresses::id.eq(address.id()))
                .select(DeliveryAddressRow::as_select())
                .first::<DeliveryAddressRow>(conn)
                .await?;
            map_address_row(updated).map_err(TransactionError::from)
        })
        .await
        .map_err(map_transaction_error)
    }

    async fn set_default(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
        _now: DateTime<Utc>,
    ) -> Result<(), DeliveryAddressRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_address_pool_error)?;
        conn.transaction::<(), TransactionError, _>(async |conn| {
            lock_owner(conn, owner_user_id).await?;
            let exists = delivery_addresses::table
                .filter(delivery_addresses::owner_user_id.eq(owner_user_id))
                .filter(delivery_addresses::id.eq(address_id))
                .select(delivery_addresses::id)
                .first::<Uuid>(conn)
                .await
                .optional()?;
            if exists.is_none() {
                return Err(DeliveryAddressRepositoryError::NotFound.into());
            }

            diesel::update(
                delivery_addresses::table
                    .filter(delivery_addresses::owner_user_id.eq(owner_user_id))
                    .filter(delivery_addresses::is_default.eq(true)),
            )
            .set((
                delivery_addresses::is_default.eq(false),
                delivery_addresses::updated_at.eq(diesel::dsl::now),
            ))
            .execute(conn)
            .await?;

            diesel::update(
                delivery_addresses::table
                    .filter(delivery_addresses::owner_user_id.eq(owner_user_id))
                    .filter(delivery_addresses::id.eq(address_id)),
            )
            .set((
                delivery_addresses::is_default.eq(true),
                delivery_addresses::updated_at.eq(diesel::dsl::now),
            ))
            .execute(conn)
            .await?;
            Ok(())
        })
        .await
        .map_err(map_transaction_error)
    }

    async fn delete(
        &self,
        owner_user_id: Uuid,
        address_id: Uuid,
    ) -> Result<(), DeliveryAddressRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_address_pool_error)?;
        conn.transaction::<(), TransactionError, _>(async |conn| {
            lock_owner(conn, owner_user_id).await?;
            let affected = diesel::delete(
                delivery_addresses::table
                    .filter(delivery_addresses::owner_user_id.eq(owner_user_id))
                    .filter(delivery_addresses::id.eq(address_id)),
            )
            .execute(conn)
            .await?;
            if affected == 0 {
                return Err(DeliveryAddressRepositoryError::NotFound.into());
            }
            Ok(())
        })
        .await
        .map_err(map_transaction_error)
    }
}

async fn lock_owner(
    conn: &mut diesel_async::AsyncPgConnection,
    owner_user_id: Uuid,
) -> Result<(), TransactionError> {
    #[derive(QueryableByName)]
    struct LockResult {
        #[diesel(sql_type = diesel::sql_types::Bool)]
        acquired: bool,
    }

    let lock_result: LockResult = sql_query(
        "SELECT pg_advisory_xact_lock(hashtextextended($1::text, 0)) IS NULL AS acquired",
    )
    .bind::<diesel::sql_types::Text, _>(owner_user_id.to_string())
    .get_result(conn)
    .await?;
    let _ = lock_result.acquired;
    Ok(())
}

async fn clear_default(
    conn: &mut diesel_async::AsyncPgConnection,
    owner_user_id: Uuid,
) -> Result<(), TransactionError> {
    diesel::update(
        delivery_addresses::table
            .filter(delivery_addresses::owner_user_id.eq(owner_user_id))
            .filter(delivery_addresses::is_default.eq(true)),
    )
    .set((
        delivery_addresses::is_default.eq(false),
        delivery_addresses::updated_at.eq(diesel::dsl::now),
    ))
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(Debug, thiserror::Error)]
enum TransactionError {
    #[error(transparent)]
    Repository(#[from] DeliveryAddressRepositoryError),
    #[error(transparent)]
    Database(#[from] diesel::result::Error),
}

fn map_transaction_error(error: TransactionError) -> DeliveryAddressRepositoryError {
    match error {
        TransactionError::Repository(error) => error,
        TransactionError::Database(error) => map_address_diesel_error(error),
    }
}
