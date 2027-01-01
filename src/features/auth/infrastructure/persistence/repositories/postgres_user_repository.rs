use async_trait::async_trait;
use chrono::{DateTime, Utc};
use diesel::{prelude::*, result::Error as DieselError, sql_query, sql_types};
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::auth::application::ports::{
        AuthUser, UserRepository, UserRepositoryError,
    },
    shared::database::DbPool,
};

#[derive(Debug, QueryableByName)]
struct AuthUserRow {
    #[diesel(sql_type = sql_types::Uuid)]
    id: Uuid,
    #[diesel(sql_type = sql_types::Varchar)]
    phone_number: String,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Timestamptz>)]
    phone_verified_at: Option<DateTime<Utc>>,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Varchar>)]
    first_name: Option<String>,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Varchar>)]
    last_name: Option<String>,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Varchar>)]
    email: Option<String>,
}

impl From<AuthUserRow> for AuthUser {
    fn from(row: AuthUserRow) -> Self {
        Self {
            id: row.id,
            phone_number: row.phone_number,
            phone_verified_at: row.phone_verified_at,
            first_name: row.first_name,
            last_name: row.last_name,
            email: row.email,
        }
    }
}

#[derive(Clone)]
pub struct PostgresUserRepository {
    pool: DbPool,
}

impl PostgresUserRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

fn map_database_error(error: DieselError) -> UserRepositoryError {
    tracing::error!("Auth user database operation failed: {error}");
    UserRepositoryError::Storage(Box::new(error))
}

fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> UserRepositoryError {
    tracing::error!("Failed to get Auth user database connection: {error}");
    UserRepositoryError::Storage(Box::new(error))
}

#[async_trait]
impl UserRepository for PostgresUserRepository {
    async fn find_or_create_customer(
        &self,
        phone_number: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<AuthUser>, UserRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let phone_number = phone_number.to_owned();

        conn.transaction::<Option<AuthUser>, DieselError, _>(async move |conn| {
            let inserted = sql_query(
                "INSERT INTO auth_users (
                    id, phone_number, phone_verified_at, status, created_at, updated_at
                 ) VALUES ($1, $2, $3, 'active', $3, $3)
                 ON CONFLICT (phone_number) DO NOTHING
                 RETURNING id",
            )
            .bind::<sql_types::Uuid, _>(Uuid::new_v4())
            .bind::<sql_types::Varchar, _>(&phone_number)
            .bind::<sql_types::Timestamptz, _>(now)
            .get_result::<InsertedUserRow>(&mut *conn)
            .await
            .optional()?;

            if let Some(inserted) = inserted {
                sql_query(
                    "INSERT INTO auth_user_roles (user_id, role_id, assigned_at)
                     SELECT $1, id, $2 FROM auth_roles WHERE code = 'customer'
                     ON CONFLICT (user_id, role_id) DO NOTHING",
                )
                .bind::<sql_types::Uuid, _>(inserted.id)
                .bind::<sql_types::Timestamptz, _>(now)
                .execute(&mut *conn)
                .await?;
            }

            sql_query(
                "UPDATE auth_users AS u
                 SET phone_verified_at = COALESCE(u.phone_verified_at, $2),
                     updated_at = GREATEST(u.updated_at, $2)
                 WHERE u.phone_number = $1
                   AND u.status = 'active'
                   AND EXISTS (
                       SELECT 1
                       FROM auth_user_roles AS ur
                       JOIN auth_roles AS r ON r.id = ur.role_id
                       WHERE ur.user_id = u.id AND r.code = 'customer'
                   )",
            )
            .bind::<sql_types::Varchar, _>(&phone_number)
            .bind::<sql_types::Timestamptz, _>(now)
            .execute(&mut *conn)
            .await?;

            let user = sql_query(
                "SELECT u.id, u.phone_number, u.phone_verified_at,
                        u.first_name, u.last_name, u.email
                 FROM auth_users AS u
                 JOIN auth_user_roles AS ur ON ur.user_id = u.id
                 JOIN auth_roles AS r ON r.id = ur.role_id
                 WHERE u.phone_number = $1
                   AND u.status = 'active'
                   AND r.code = 'customer'
                 FOR UPDATE OF u",
            )
            .bind::<sql_types::Varchar, _>(&phone_number)
            .get_result::<AuthUserRow>(&mut *conn)
            .await
            .optional()?;

            Ok(user.map(Into::into))
        })
        .await
        .map_err(map_database_error)
    }

    async fn find_active_staff_by_phone(
        &self,
        phone_number: &str,
        verified_at: DateTime<Utc>,
    ) -> Result<Option<AuthUser>, UserRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let phone_number = phone_number.to_owned();

        conn.transaction::<Option<AuthUser>, DieselError, _>(async move |conn| {
            sql_query(
                "UPDATE auth_users AS u
                 SET phone_verified_at = COALESCE(u.phone_verified_at, $2),
                     updated_at = GREATEST(u.updated_at, $2)
                 WHERE u.phone_number = $1
                   AND u.status = 'active'
                   AND EXISTS (
                       SELECT 1
                       FROM auth_user_roles AS ur
                       JOIN auth_roles AS r ON r.id = ur.role_id
                       WHERE ur.user_id = u.id
                         AND r.code IN (
                           'support_operator', 'catalog_manager', 'order_manager',
                           'admin', 'super_admin'
                         )
                   )",
            )
            .bind::<sql_types::Varchar, _>(&phone_number)
            .bind::<sql_types::Timestamptz, _>(verified_at)
            .execute(&mut *conn)
            .await?;

            let user = sql_query(
                "SELECT u.id, u.phone_number, u.phone_verified_at,
                        u.first_name, u.last_name, u.email
                 FROM auth_users AS u
                 WHERE u.phone_number = $1
                   AND u.status = 'active'
                   AND EXISTS (
                       SELECT 1
                       FROM auth_user_roles AS ur
                       JOIN auth_roles AS r ON r.id = ur.role_id
                       WHERE ur.user_id = u.id
                         AND r.code IN (
                           'support_operator', 'catalog_manager', 'order_manager',
                           'admin', 'super_admin'
                         )
                   )
                 FOR UPDATE OF u",
            )
            .bind::<sql_types::Varchar, _>(&phone_number)
            .get_result::<AuthUserRow>(&mut *conn)
            .await
            .optional()?;

            Ok(user.map(Into::into))
        })
        .await
        .map_err(map_database_error)
    }
}

#[derive(Debug, QueryableByName)]
struct InsertedUserRow {
    #[diesel(sql_type = sql_types::Uuid)]
    id: Uuid,
}
