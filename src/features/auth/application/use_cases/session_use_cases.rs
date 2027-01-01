use std::{net::IpAddr, sync::Arc};

use chrono::{DateTime, Duration, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::features::auth::{
    application::ports::{
        ActiveSessionSummary, NewSession, SessionRepository, SessionRepositoryError,
    },
    domain::{AuthenticatedPrincipal, SessionAudience, SessionToken},
};

#[derive(Debug, Clone, Default)]
pub struct SessionMetadata {
    pub device_name: Option<String>,
    pub user_agent: Option<String>,
    pub ip_address: Option<IpAddr>,
}

#[derive(Debug)]
pub struct CreateSessionInput {
    pub user_id: Uuid,
    pub audience: SessionAudience,
    pub metadata: SessionMetadata,
}

#[derive(Debug)]
pub struct IssuedSession {
    pub session_id: Uuid,
    /// Raw bearer credential. The HTTP layer must send it only as a Secure,
    /// HttpOnly cookie and must never log or persist it.
    pub token: SessionToken,
    pub idle_expires_at: DateTime<Utc>,
    pub absolute_expires_at: DateTime<Utc>,
}

#[derive(Debug, Error)]
pub enum SessionUseCaseError {
    #[error("Invalid session configuration or metadata: {0}")]
    InvalidInput(String),
    #[error(transparent)]
    Repository(#[from] SessionRepositoryError),
}

fn normalize_metadata(metadata: SessionMetadata) -> Result<SessionMetadata, SessionUseCaseError> {
    fn normalize(
        value: Option<String>,
        max_chars: usize,
        field: &str,
    ) -> Result<Option<String>, SessionUseCaseError> {
        let value = value.map(|value| value.trim().to_owned());
        match value {
            Some(value) if value.is_empty() => Ok(None),
            Some(value) if value.chars().count() > max_chars => {
                Err(SessionUseCaseError::InvalidInput(format!(
                    "{field} exceeds {max_chars} characters"
                )))
            }
            value => Ok(value),
        }
    }

    Ok(SessionMetadata {
        device_name: normalize(metadata.device_name, 120, "Device name")?,
        user_agent: normalize(metadata.user_agent, 512, "User agent")?,
        ip_address: metadata.ip_address,
    })
}

pub struct CreateSession {
    repository: Arc<dyn SessionRepository>,
    idle_timeout: Duration,
    absolute_timeout: Duration,
}

impl CreateSession {
    pub fn new(
        repository: Arc<dyn SessionRepository>,
        idle_timeout: Duration,
        absolute_timeout: Duration,
    ) -> Result<Self, SessionUseCaseError> {
        if idle_timeout <= Duration::zero()
            || absolute_timeout <= Duration::zero()
            || idle_timeout > absolute_timeout
        {
            return Err(SessionUseCaseError::InvalidInput(
                "Session timeouts must be positive and idle timeout cannot exceed absolute timeout"
                    .to_owned(),
            ));
        }

        Ok(Self {
            repository,
            idle_timeout,
            absolute_timeout,
        })
    }

    pub async fn execute(
        &self,
        input: CreateSessionInput,
        now: DateTime<Utc>,
    ) -> Result<IssuedSession, SessionUseCaseError> {
        let metadata = normalize_metadata(input.metadata)?;
        let absolute_expires_at =
            now.checked_add_signed(self.absolute_timeout)
                .ok_or_else(|| {
                    SessionUseCaseError::InvalidInput(
                        "Absolute session expiry is out of range".to_owned(),
                    )
                })?;
        let idle_expires_at = now.checked_add_signed(self.idle_timeout).ok_or_else(|| {
            SessionUseCaseError::InvalidInput("Idle session expiry is out of range".to_owned())
        })?;

        let token = SessionToken::generate();
        let session_id = Uuid::new_v4();
        self.repository
            .create(NewSession {
                id: session_id,
                user_id: input.user_id,
                audience: input.audience,
                token_hash: token.token_hash(),
                device_name: metadata.device_name,
                user_agent: metadata.user_agent,
                ip_address: metadata.ip_address,
                created_at: now,
                last_seen_at: now,
                idle_expires_at,
                absolute_expires_at,
            })
            .await?;

        Ok(IssuedSession {
            session_id,
            token,
            idle_expires_at,
            absolute_expires_at,
        })
    }
}

pub struct ValidateSession {
    repository: Arc<dyn SessionRepository>,
    idle_timeout: Duration,
}

impl ValidateSession {
    pub fn new(
        repository: Arc<dyn SessionRepository>,
        idle_timeout: Duration,
    ) -> Result<Self, SessionUseCaseError> {
        if idle_timeout <= Duration::zero() {
            return Err(SessionUseCaseError::InvalidInput(
                "Session idle timeout must be positive".to_owned(),
            ));
        }
        Ok(Self {
            repository,
            idle_timeout,
        })
    }

    /// Invalid token syntax is treated as an unauthenticated request, not an
    /// infrastructure failure.
    pub async fn execute(
        &self,
        raw_token: &str,
        audience: SessionAudience,
        now: DateTime<Utc>,
    ) -> Result<Option<AuthenticatedPrincipal>, SessionUseCaseError> {
        let Some(token) = SessionToken::parse(raw_token) else {
            return Ok(None);
        };

        let Some(session) = self
            .repository
            .validate_and_touch(token.token_hash(), audience, now, self.idle_timeout)
            .await?
        else {
            return Ok(None);
        };

        Ok(Some(AuthenticatedPrincipal::new(
            session.user_id,
            session.id,
            session.audience,
            session.permissions,
        )))
    }
}

pub struct ListActiveSessions {
    repository: Arc<dyn SessionRepository>,
}

impl ListActiveSessions {
    pub fn new(repository: Arc<dyn SessionRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        now: DateTime<Utc>,
    ) -> Result<Vec<ActiveSessionSummary>, SessionUseCaseError> {
        self.repository
            .list_active_for_user(user_id, audience, now)
            .await
            .map_err(Into::into)
    }
}

pub struct RevokeSession {
    repository: Arc<dyn SessionRepository>,
}

impl RevokeSession {
    pub fn new(repository: Arc<dyn SessionRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        session_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<bool, SessionUseCaseError> {
        self.repository
            .revoke_session(session_id, user_id, now)
            .await
            .map_err(Into::into)
    }
}

pub struct RevokeAllSessions {
    repository: Arc<dyn SessionRepository>,
}

impl RevokeAllSessions {
    pub fn new(repository: Arc<dyn SessionRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        now: DateTime<Utc>,
    ) -> Result<u64, SessionUseCaseError> {
        self.repository
            .revoke_all(user_id, audience, now)
            .await
            .map_err(Into::into)
    }
}

pub struct RevokeOtherSessions {
    repository: Arc<dyn SessionRepository>,
}

impl RevokeOtherSessions {
    pub fn new(repository: Arc<dyn SessionRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        user_id: Uuid,
        audience: SessionAudience,
        except_session_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<u64, SessionUseCaseError> {
        self.repository
            .revoke_others(user_id, audience, except_session_id, now)
            .await
            .map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_session_rejects_non_positive_or_inverted_timeouts() {
        let repository =
            Arc::new(crate::features::auth::application::ports::MockSessionRepository::new());
        assert!(
            CreateSession::new(repository.clone(), Duration::zero(), Duration::hours(1),).is_err()
        );
        assert!(
            CreateSession::new(repository.clone(), Duration::hours(2), Duration::hours(1),)
                .is_err()
        );
        assert!(ValidateSession::new(repository, Duration::seconds(-1)).is_err());
    }

    #[test]
    fn metadata_is_trimmed_and_blank_values_are_omitted() {
        let normalized = normalize_metadata(SessionMetadata {
            device_name: Some("  Desktop  ".to_owned()),
            user_agent: Some("   ".to_owned()),
            ip_address: None,
        })
        .expect("valid metadata");

        assert_eq!(normalized.device_name.as_deref(), Some("Desktop"));
        assert!(normalized.user_agent.is_none());
    }

    #[test]
    fn metadata_limits_are_enforced_before_persistence() {
        let error = normalize_metadata(SessionMetadata {
            device_name: Some("x".repeat(121)),
            ..SessionMetadata::default()
        })
        .expect_err("device name must be limited");

        assert!(matches!(error, SessionUseCaseError::InvalidInput(_)));
    }
}
