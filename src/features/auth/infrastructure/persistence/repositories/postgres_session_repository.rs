use std::net::IpAddr;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use diesel::{prelude::*, result::Error as DieselError, sql_query, sql_types};
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use crate::{
    features::auth::{
        application::ports::{
            ActiveSession, ActiveSessionSummary, NewSession, SessionRepository,
            SessionRepositoryError,
        },
        domain::SessionAudience,
    },
    shared::database::DbPool,
};

#[derive(Debug, QueryableByName)]
struct ActiveSessionRow {
    #[diesel(sql_type = sql_types::Uuid)]
    id: Uuid,
    #[diesel(sql_type = sql_types::Uuid)]
    user_id: Uuid,
    #[diesel(sql_type = sql_types::Text)]
    audience: String,
    #[diesel(sql_type = sql_types::Array<sql_types::Text>)]
    permissions: Vec<String>,
}

#[derive(Debug, QueryableByName)]
struct ActiveSessionSummaryRow {
    #[diesel(sql_type = sql_types::Uuid)]
    id: Uuid,
    #[diesel(sql_type = sql_types::Text)]
    audience: String,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Varchar>)]
    device_name: Option<String>,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Varchar>)]
    user_agent: Option<String>,
    #[diesel(sql_type = sql_types::Nullable<sql_types::Text>)]
    ip_address: Option<String>,
    #[diesel(sql_type = sql_types::Timestamptz)]
    created_at: DateTime<Utc>,
    #[diesel(sql_type = sql_types::Timestamptz)]
    last_seen_at: DateTime<Utc>,
    #[diesel(sql_type = sql_types::Timestamptz)]
    idle_expires_at: DateTime<Utc>,
    #[diesel(sql_type = sql_types::Timestamptz)]
    absolute_expires_at: DateTime<Utc>,
}

#[derive(Clone)]
pub struct PostgresSessionRepository {
    pool: DbPool,
}

impl PostgresSessionRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

fn map_database_error(error: DieselError) -> SessionRepositoryError {
    tracing::error!("Auth session database operation failed: {error}");
    SessionRepositoryError::Storage(Box::new(error))
}

fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> SessionRepositoryError {
    tracing::error!("Failed to get Auth database connection: {error}");
    SessionRepositoryError::Storage(Box::new(error))
}

fn map_audience(value: String) -> Result<SessionAudience, SessionRepositoryError> {
    match value.as_str() {
        "customer" => Ok(SessionAudience::Customer),
        "admin" => Ok(SessionAudience::Admin),
        _ => Err(SessionRepositoryError::InvalidStoredData(format!(
            "Unknown session audience: {value}"
        ))),
    }
}

#[async_trait]
impl SessionRepository for PostgresSessionRepository {
    async fn create(&self, session: NewSession) -> Result<(), SessionRepositoryError> {
        if session.created_at > session.last_seen_at
            || session.last_seen_at >= session.idle_expires_at
            || session.idle_expires_at > session.absolute_expires_at
        {
            return Err(SessionRepositoryError::InvalidStoredData(
                "Session timestamps do not satisfy the expiry invariants".to_owned(),
            ));
        }

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let ip_address = session.ip_address.map(|address| address.to_string());
        let token_hash = session.token_hash.to_vec();

        let affected = sql_query(
            "INSERT INTO auth_sessions (
                id, user_id, audience, token_hash, device_name, user_agent,
                ip_address, created_at, last_seen_at, idle_expires_at,
                absolute_expires_at
             )
             SELECT
                $1, $2, $3, $4, $5, $6, $7::inet, $8, $9, $10, $11
             FROM auth_users AS u
             WHERE u.id = $2
               AND u.status = 'active'
               AND (
                    $3 = 'customer'
                    OR EXISTS (
                        SELECT 1
                        FROM auth_user_roles AS user_role
                        JOIN auth_roles AS role ON role.id = user_role.role_id
                        WHERE user_role.user_id = u.id
                          AND role.code IN (
                              'support_operator',
                              'catalog_manager',
                              'order_manager',
                              'admin',
                              'super_admin'
                          )
                    )
               )",
        )
        .bind::<sql_types::Uuid, _>(session.id)
        .bind::<sql_types::Uuid, _>(session.user_id)
        .bind::<sql_types::Varchar, _>(session.audience.as_str())
        .bind::<sql_types::Binary, _>(token_hash)
        .bind::<sql_types::Nullable<sql_types::Varchar>, _>(session.device_name)
        .bind::<sql_types::Nullable<sql_types::Varchar>, _>(session.user_agent)
        .bind::<sql_types::Nullable<sql_types::Text>, _>(ip_address)
        .bind::<sql_types::Timestamptz, _>(session.created_at)
        .bind::<sql_types::Timestamptz, _>(session.last_seen_at)
        .bind::<sql_types::Timestamptz, _>(session.idle_expires_at)
        .bind::<sql_types::Timestamptz, _>(session.absolute_expires_at)
        .execute(&mut conn)
        .await
        .map_err(map_database_error)?;

        if affected == 0 {
            return Err(SessionRepositoryError::InvalidStoredData(
                "Cannot create a session for an inactive or unauthorized user".to_owned(),
            ));
        }

        Ok(())
    }

    async fn validate_and_touch(
        &self,
        token_hash: [u8; 32],
        audience: SessionAudience,
        now: DateTime<Utc>,
        idle_timeout: Duration,
    ) -> Result<Option<ActiveSession>, SessionRepositoryError> {
        if idle_timeout <= Duration::zero() {
            return Err(SessionRepositoryError::InvalidStoredData(
                "Session idle timeout must be positive".to_owned(),
            ));
        }
        let requested_idle_expiry = now + idle_timeout;
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;

        let row = sql_query(
            "WITH updated AS (
                UPDATE auth_sessions AS s
                SET last_seen_at = GREATEST(s.last_seen_at, $3),
                    idle_expires_at = LEAST(
                        GREATEST(s.idle_expires_at, $4),
                        s.absolute_expires_at
                    )
                FROM auth_users AS u
                WHERE s.user_id = u.id
                  AND s.token_hash = $1
                  AND s.audience = $2
                  AND s.revoked_at IS NULL
                  AND s.idle_expires_at > $3
                  AND s.absolute_expires_at > $3
                  AND u.status = 'active'
                  AND (
                      s.audience = 'customer'
                      OR EXISTS (
                          SELECT 1
                          FROM auth_user_roles AS user_role
                          JOIN auth_roles AS role ON role.id = user_role.role_id
                          WHERE user_role.user_id = u.id
                            AND role.code IN (
                              'support_operator',
                              'catalog_manager',
                              'order_manager',
                              'admin',
                              'super_admin'
                          )
                      )
                  )
                RETURNING s.id, s.user_id, s.audience
             )
             SELECT
                updated.id,
                updated.user_id,
                updated.audience::text AS audience,
                COALESCE(
                    array_agg(DISTINCT permission.code::text)
                        FILTER (WHERE permission.code IS NOT NULL),
                    ARRAY[]::text[]
                ) AS permissions
             FROM updated
             LEFT JOIN auth_user_roles AS user_role
                ON user_role.user_id = updated.user_id
             LEFT JOIN auth_role_permissions AS role_permission
                ON role_permission.role_id = user_role.role_id
             LEFT JOIN auth_permissions AS permission
                ON permission.id = role_permission.permission_id
             GROUP BY updated.id, updated.user_id, updated.audience",
        )
        .bind::<sql_types::Binary, _>(token_hash.to_vec())
        .bind::<sql_types::Varchar, _>(audience.as_str())
        .bind::<sql_types::Timestamptz, _>(now)
        .bind::<sql_types::Timestamptz, _>(requested_idle_expiry)
        .get_result::<ActiveSessionRow>(&mut conn)
        .await
        .optional()
        .map_err(map_database_error)?;

        row.map(|row| {
            Ok(ActiveSession {
                id: row.id,
                user_id: row.user_id,
                audience: map_audience(row.audience)?,
                permissions: row.permissions,
            })
        })
        .transpose()
    }

    async fn list_active_for_user(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        now: DateTime<Utc>,
    ) -> Result<Vec<ActiveSessionSummary>, SessionRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let rows = sql_query(
            "SELECT
                id,
                audience::text AS audience,
                device_name,
                user_agent,
                ip_address::text AS ip_address,
                created_at,
                last_seen_at,
                idle_expires_at,
                absolute_expires_at
             FROM auth_sessions
             WHERE user_id = $1
               AND audience = $2
               AND revoked_at IS NULL
               AND idle_expires_at > $3
               AND absolute_expires_at > $3
             ORDER BY last_seen_at DESC, created_at DESC",
        )
        .bind::<sql_types::Uuid, _>(user_id)
        .bind::<sql_types::Varchar, _>(audience.as_str())
        .bind::<sql_types::Timestamptz, _>(now)
        .load::<ActiveSessionSummaryRow>(&mut conn)
        .await
        .map_err(map_database_error)?;

        rows.into_iter()
            .map(|row| {
                let ip_address = row
                    .ip_address
                    .map(|value| {
                        value.parse::<IpAddr>().map_err(|error| {
                            SessionRepositoryError::InvalidStoredData(format!(
                                "Invalid stored session IP address: {error}"
                            ))
                        })
                    })
                    .transpose()?;

                Ok(ActiveSessionSummary {
                    id: row.id,
                    audience: map_audience(row.audience)?,
                    device_name: row.device_name,
                    user_agent: row.user_agent,
                    ip_address,
                    created_at: row.created_at,
                    last_seen_at: row.last_seen_at,
                    idle_expires_at: row.idle_expires_at,
                    absolute_expires_at: row.absolute_expires_at,
                })
            })
            .collect()
    }

    async fn revoke_session(
        &self,
        session_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<bool, SessionRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let affected = diesel::update(
            crate::schema::auth_sessions::table
                .filter(crate::schema::auth_sessions::id.eq(session_id))
                .filter(crate::schema::auth_sessions::user_id.eq(user_id))
                .filter(crate::schema::auth_sessions::revoked_at.is_null()),
        )
        .set(crate::schema::auth_sessions::revoked_at.eq(now))
        .execute(&mut conn)
        .await
        .map_err(map_database_error)?;

        Ok(affected > 0)
    }

    async fn revoke_all(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        now: DateTime<Utc>,
    ) -> Result<u64, SessionRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let affected = diesel::update(
            crate::schema::auth_sessions::table
                .filter(crate::schema::auth_sessions::user_id.eq(user_id))
                .filter(crate::schema::auth_sessions::audience.eq(audience.as_str()))
                .filter(crate::schema::auth_sessions::revoked_at.is_null()),
        )
        .set(crate::schema::auth_sessions::revoked_at.eq(now))
        .execute(&mut conn)
        .await
        .map_err(map_database_error)?;

        Ok(affected as u64)
    }

    async fn revoke_others(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        except_session_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<u64, SessionRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let affected = diesel::update(
            crate::schema::auth_sessions::table
                .filter(crate::schema::auth_sessions::user_id.eq(user_id))
                .filter(crate::schema::auth_sessions::audience.eq(audience.as_str()))
                .filter(crate::schema::auth_sessions::id.ne(except_session_id))
                .filter(crate::schema::auth_sessions::revoked_at.is_null()),
        )
        .set(crate::schema::auth_sessions::revoked_at.eq(now))
        .execute(&mut conn)
        .await
        .map_err(map_database_error)?;

        Ok(affected as u64)
    }
}
