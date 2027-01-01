use async_trait::async_trait;
use chrono::{DateTime, Utc};
use diesel::{prelude::*, result::Error as DieselError, sql_query, sql_types};
use diesel_async::{AsyncConnection, RunQueryDsl};
use uuid::Uuid;

use crate::{
    features::auth::{
        application::ports::{
            NewOtpChallenge, OtpChallengeRepository, OtpChallengeRepositoryError,
            OtpVerificationResult,
        },
        domain::{OtpCode, OtpPurpose},
    },
    shared::database::DbPool,
};

#[derive(Debug, QueryableByName)]
struct CoolingDownRow {
    #[diesel(sql_type = sql_types::Bool)]
    cooling_down: bool,
}

#[derive(Debug, QueryableByName)]
struct EligibilityRow {
    #[diesel(sql_type = sql_types::Bool)]
    eligible: bool,
}

#[derive(Debug, QueryableByName)]
struct AdvisoryLockRow {
    #[diesel(sql_type = sql_types::Text)]
    lock_result: String,
}

#[derive(Debug, QueryableByName)]
struct OtpChallengeRow {
    #[diesel(sql_type = sql_types::Uuid)]
    id: Uuid,
    #[diesel(sql_type = sql_types::Binary)]
    code_hash: Vec<u8>,
    #[diesel(sql_type = sql_types::Timestamptz)]
    expires_at: DateTime<Utc>,
    #[diesel(sql_type = sql_types::SmallInt)]
    attempt_count: i16,
}

#[derive(Clone)]
pub struct PostgresOtpChallengeRepository {
    pool: DbPool,
}

impl PostgresOtpChallengeRepository {
    pub fn new(pool: DbPool) -> Self {
        Self { pool }
    }
}

fn map_database_error(error: DieselError) -> OtpChallengeRepositoryError {
    tracing::error!("Auth OTP database operation failed: {error}");
    OtpChallengeRepositoryError::Storage(Box::new(error))
}

fn map_pool_error(
    error: diesel_async::pooled_connection::deadpool::PoolError,
) -> OtpChallengeRepositoryError {
    tracing::error!("Failed to get Auth database connection: {error}");
    OtpChallengeRepositoryError::Storage(Box::new(error))
}

fn valid_challenge(challenge: &NewOtpChallenge) -> bool {
    challenge.phone_number.starts_with('+')
        && challenge.phone_number.len() >= 9
        && challenge.phone_number.len() <= 16
        && challenge
            .phone_number
            .as_bytes()
            .get(1)
            .is_some_and(u8::is_ascii_digit)
        && challenge
            .phone_number
            .as_bytes()
            .get(1)
            .is_some_and(|byte| (b'1'..=b'9').contains(byte))
        && challenge.phone_number[1..]
            .bytes()
            .all(|byte| byte.is_ascii_digit())
        && challenge.created_at < challenge.expires_at
        && challenge.created_at <= challenge.resend_after
}

#[async_trait]
impl OtpChallengeRepository for PostgresOtpChallengeRepository {
    async fn is_eligible(
        &self,
        phone_number: &str,
        purpose: OtpPurpose,
    ) -> Result<bool, OtpChallengeRepositoryError> {
        if purpose == OtpPurpose::CustomerLogin {
            return Ok(true);
        }

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let eligible = sql_query(
            "SELECT EXISTS (
                SELECT 1
                FROM auth_users AS u
                JOIN auth_user_roles AS ur ON ur.user_id = u.id
                JOIN auth_roles AS r ON r.id = ur.role_id
                WHERE u.phone_number = $1
                  AND u.status = 'active'
                  AND r.code IN (
                    'support_operator', 'catalog_manager', 'order_manager',
                    'admin', 'super_admin'
                  )
            ) AS eligible",
        )
        .bind::<sql_types::Varchar, _>(phone_number)
        .get_result::<EligibilityRow>(&mut conn)
        .await
        .map_err(map_database_error)?;

        Ok(eligible.eligible)
    }

    async fn create(
        &self,
        challenge: NewOtpChallenge,
    ) -> Result<bool, OtpChallengeRepositoryError> {
        if !valid_challenge(&challenge) {
            return Err(OtpChallengeRepositoryError::InvalidData(
                "OTP challenge violates phone or timestamp invariants".to_owned(),
            ));
        }

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let lock_key = format!("{}:{}", challenge.phone_number, challenge.purpose.as_str());
        conn.transaction::<bool, DieselError, _>(async move |conn| {
            let lock = sql_query(
                    "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))::text AS lock_result",
                )
                .bind::<sql_types::Text, _>(&lock_key)
                .get_result::<AdvisoryLockRow>(&mut *conn)
                .await?;
                let _ = lock.lock_result;

                let cooldown = sql_query(
                    "SELECT EXISTS (
                        SELECT 1 FROM auth_otp_challenges
                        WHERE phone_number = $1
                          AND purpose = $2
                          AND consumed_at IS NULL
                          AND resend_after > $3
                    ) AS cooling_down",
                )
                .bind::<sql_types::Varchar, _>(&challenge.phone_number)
                .bind::<sql_types::Varchar, _>(challenge.purpose.as_str())
                .bind::<sql_types::Timestamptz, _>(challenge.created_at)
                .get_result::<CoolingDownRow>(&mut *conn)
                .await?;

                if cooldown.cooling_down {
                    return Ok(false);
                }

                sql_query(
                    "UPDATE auth_otp_challenges
                     SET consumed_at = $3
                     WHERE phone_number = $1
                       AND purpose = $2
                       AND consumed_at IS NULL",
                )
                .bind::<sql_types::Varchar, _>(&challenge.phone_number)
                .bind::<sql_types::Varchar, _>(challenge.purpose.as_str())
                .bind::<sql_types::Timestamptz, _>(challenge.created_at)
                .execute(&mut *conn)
                .await?;

                sql_query(
                    "INSERT INTO auth_otp_challenges (
                        id, phone_number, purpose, code_hash,
                        created_at, expires_at, resend_after, attempt_count
                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, 0)",
                )
                .bind::<sql_types::Uuid, _>(challenge.id)
                .bind::<sql_types::Varchar, _>(&challenge.phone_number)
                .bind::<sql_types::Varchar, _>(challenge.purpose.as_str())
                .bind::<sql_types::Binary, _>(challenge.code_hash.to_vec())
                .bind::<sql_types::Timestamptz, _>(challenge.created_at)
                .bind::<sql_types::Timestamptz, _>(challenge.expires_at)
                .bind::<sql_types::Timestamptz, _>(challenge.resend_after)
                .execute(&mut *conn)
                .await?;

                Ok(true)
            })
        .await
        .map_err(map_database_error)
    }

    async fn consume(
        &self,
        challenge_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), OtpChallengeRepositoryError> {
        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        sql_query(
            "UPDATE auth_otp_challenges
             SET consumed_at = $2
             WHERE id = $1 AND consumed_at IS NULL",
        )
        .bind::<sql_types::Uuid, _>(challenge_id)
        .bind::<sql_types::Timestamptz, _>(now)
        .execute(&mut conn)
        .await
        .map_err(map_database_error)?;
        Ok(())
    }

    async fn verify_and_consume(
        &self,
        phone_number: &str,
        purpose: OtpPurpose,
        code: &OtpCode,
        hmac_key: &[u8; 32],
        now: DateTime<Utc>,
        max_attempts: i16,
    ) -> Result<OtpVerificationResult, OtpChallengeRepositoryError> {
        if max_attempts <= 0 || max_attempts > 10 {
            return Err(OtpChallengeRepositoryError::InvalidData(
                "Maximum OTP attempts must be between 1 and 10".to_owned(),
            ));
        }

        let mut conn = self.pool.get().await.map_err(map_pool_error)?;
        let phone_number = phone_number.to_owned();
        let key = *hmac_key;
        let code = code.clone();

        conn.transaction::<OtpVerificationResult, DieselError, _>(async move |conn| {
            let challenge = sql_query(
                    "SELECT id, code_hash, expires_at, attempt_count
                     FROM auth_otp_challenges
                     WHERE phone_number = $1
                       AND purpose = $2
                       AND consumed_at IS NULL
                     ORDER BY created_at DESC
                     LIMIT 1
                     FOR UPDATE",
                )
                .bind::<sql_types::Varchar, _>(&phone_number)
                .bind::<sql_types::Varchar, _>(purpose.as_str())
                .get_result::<OtpChallengeRow>(&mut *conn)
                .await
                .optional()?;

                let Some(challenge) = challenge else {
                    return Ok(OtpVerificationResult::NotFound);
                };

                if now >= challenge.expires_at {
                    sql_query("UPDATE auth_otp_challenges SET consumed_at = $2 WHERE id = $1")
                        .bind::<sql_types::Uuid, _>(challenge.id)
                        .bind::<sql_types::Timestamptz, _>(now)
                        .execute(&mut *conn)
                        .await?;
                    return Ok(OtpVerificationResult::Expired);
                }

                if challenge.attempt_count >= max_attempts {
                    sql_query("UPDATE auth_otp_challenges SET consumed_at = $2 WHERE id = $1")
                        .bind::<sql_types::Uuid, _>(challenge.id)
                        .bind::<sql_types::Timestamptz, _>(now)
                        .execute(&mut *conn)
                        .await?;
                    return Ok(OtpVerificationResult::Locked);
                }

                let matches = code.digest_matches(
                    &key,
                    challenge.id,
                    &phone_number,
                    purpose,
                    &challenge.code_hash,
                );

                if matches {
                    sql_query("UPDATE auth_otp_challenges SET consumed_at = $2 WHERE id = $1")
                        .bind::<sql_types::Uuid, _>(challenge.id)
                        .bind::<sql_types::Timestamptz, _>(now)
                        .execute(&mut *conn)
                        .await?;
                    return Ok(OtpVerificationResult::Verified);
                }

                let next_attempt = challenge.attempt_count + 1;
                sql_query(
                    "UPDATE auth_otp_challenges
                     SET attempt_count = $2,
                         consumed_at = CASE WHEN $2 >= $3 THEN $4 ELSE consumed_at END
                     WHERE id = $1",
                )
                .bind::<sql_types::Uuid, _>(challenge.id)
                .bind::<sql_types::SmallInt, _>(next_attempt)
                .bind::<sql_types::SmallInt, _>(max_attempts)
                .bind::<sql_types::Timestamptz, _>(now)
                .execute(&mut *conn)
                .await?;

                if next_attempt >= max_attempts {
                    Ok(OtpVerificationResult::Locked)
                } else {
                    Ok(OtpVerificationResult::Invalid)
                }
            })
        .await
        .map_err(map_database_error)
    }
}
