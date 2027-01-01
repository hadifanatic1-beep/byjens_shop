//! Persistence contract for one-time password challenges.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::features::auth::domain::{OtpCode, OtpPurpose};

#[derive(Debug, Clone)]
pub struct NewOtpChallenge {
    pub id: Uuid,
    pub phone_number: String,
    pub purpose: OtpPurpose,
    pub code_hash: [u8; 32],
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub resend_after: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtpVerificationResult {
    Verified,
    Invalid,
    Expired,
    Locked,
    NotFound,
}

#[derive(Debug, thiserror::Error)]
pub enum OtpChallengeRepositoryError {
    #[error("Invalid OTP challenge data: {0}")]
    InvalidData(String),
    #[error("OTP challenge storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OtpChallengeRepository: Send + Sync {
    /// Customer login may create accounts; admin login is restricted to
    /// pre-provisioned active staff accounts.
    async fn is_eligible(
        &self,
        phone_number: &str,
        purpose: OtpPurpose,
    ) -> Result<bool, OtpChallengeRepositoryError>;

    /// Atomically enforce the resend cooldown, consume older challenges, and
    /// insert the new challenge. Returns false while the phone is cooling down.
    async fn create(&self, challenge: NewOtpChallenge)
    -> Result<bool, OtpChallengeRepositoryError>;

    /// Consume a challenge when delivery fails, so an undelivered code cannot be used.
    async fn consume(
        &self,
        challenge_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), OtpChallengeRepositoryError>;

    /// Verify and consume under a row lock. The adapter must compare digests
    /// without early exit and atomically count failed attempts.
    async fn verify_and_consume(
        &self,
        phone_number: &str,
        purpose: OtpPurpose,
        code: &OtpCode,
        hmac_key: &[u8; 32],
        now: DateTime<Utc>,
        max_attempts: i16,
    ) -> Result<OtpVerificationResult, OtpChallengeRepositoryError>;
}
