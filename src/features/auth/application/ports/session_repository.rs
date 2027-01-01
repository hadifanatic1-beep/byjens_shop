//! Persistence contract for server-side authentication sessions.
//!
//! The adapter owns database-specific concurrency and mapping details. In
//! particular, `validate_and_touch` must be one atomic database operation:
//! reject revoked/expired sessions, enforce the audience and active user,
//! then update last-seen and idle expiry without extending absolute expiry.

use std::net::IpAddr;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::features::auth::domain::SessionAudience;

/// Data required to persist a newly authenticated session.
#[derive(Debug, Clone)]
pub struct NewSession {
    pub id: Uuid,
    pub user_id: Uuid,
    pub audience: SessionAudience,
    /// SHA-256 digest of the opaque bearer token; never the raw token.
    pub token_hash: [u8; 32],
    pub device_name: Option<String>,
    pub user_agent: Option<String>,
    pub ip_address: Option<IpAddr>,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub idle_expires_at: DateTime<Utc>,
    pub absolute_expires_at: DateTime<Utc>,
}

/// A session accepted by the repository's atomic validation/touch operation.
#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub id: Uuid,
    pub user_id: Uuid,
    pub audience: SessionAudience,
    /// Effective permissions resolved from the user's current roles.
    pub permissions: Vec<String>,
}

/// Public, non-secret metadata for an active session owned by the caller.
#[derive(Debug, Clone)]
pub struct ActiveSessionSummary {
    pub id: Uuid,
    pub audience: SessionAudience,
    pub device_name: Option<String>,
    pub user_agent: Option<String>,
    pub ip_address: Option<IpAddr>,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub idle_expires_at: DateTime<Utc>,
    pub absolute_expires_at: DateTime<Utc>,
}

#[derive(Debug, Error)]
pub enum SessionRepositoryError {
    #[error("Stored session data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Session storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait SessionRepository: Send + Sync {
    /// Insert a session. The adapter must persist only `token_hash`.
    async fn create(&self, session: NewSession) -> Result<(), SessionRepositoryError>;

    /// Validate a token hash and refresh idle expiry atomically.
    ///
    /// Return `None` for an unknown, revoked, expired, wrong-audience, or
    /// inactive-user session. The new idle expiry must be
    /// `min(now + idle_timeout, absolute_expires_at)`.
    async fn validate_and_touch(
        &self,
        token_hash: [u8; 32],
        audience: SessionAudience,
        now: DateTime<Utc>,
        idle_timeout: Duration,
    ) -> Result<Option<ActiveSession>, SessionRepositoryError>;

    /// List the caller's active sessions for one audience, newest activity first.
    async fn list_active_for_user(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        now: DateTime<Utc>,
    ) -> Result<Vec<ActiveSessionSummary>, SessionRepositoryError>;

    /// Revoke one session only if it belongs to the supplied user.
    async fn revoke_session(
        &self,
        session_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<bool, SessionRepositoryError>;

    /// Revoke every active session for a user and audience.
    async fn revoke_all(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        now: DateTime<Utc>,
    ) -> Result<u64, SessionRepositoryError>;

    /// Revoke all other active sessions, preserving the current session.
    async fn revoke_others(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        except_session_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<u64, SessionRepositoryError>;
}
