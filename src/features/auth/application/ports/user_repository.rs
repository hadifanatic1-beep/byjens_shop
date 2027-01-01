//! Persistence contract for Auth-owned user identity and contact data.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub id: Uuid,
    pub phone_number: String,
    pub phone_verified_at: Option<DateTime<Utc>>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum UserRepositoryError {
    #[error("Stored Auth user data is invalid: {0}")]
    InvalidStoredData(String),
    #[error("Auth user storage error: {0}")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait UserRepository: Send + Sync {
    /// Creates a customer account on first verified login. Existing accounts
    /// are returned only when active and already assigned the customer role.
    async fn find_or_create_customer(
        &self,
        phone_number: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<AuthUser>, UserRepositoryError>;

    /// Re-checks staff eligibility at verification time; role changes between
    /// OTP request and verification must take effect immediately.
    async fn find_active_staff_by_phone(
        &self,
        phone_number: &str,
        verified_at: DateTime<Utc>,
    ) -> Result<Option<AuthUser>, UserRepositoryError>;
}
